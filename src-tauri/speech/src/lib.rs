use std::{fmt, path::Path};

pub trait SpeechEngine {
    /// One complete dictation in mono signed PCM16 at 16 kHz.
    fn transcribe(&mut self, samples: &[i16]) -> Result<String, SpeechError>;
}

#[derive(Debug, PartialEq, Eq)]
pub enum SpeechError {
    MissingModel,
    InvalidModel,
    EngineUnavailable,
    RecognitionFailed,
}

impl fmt::Display for SpeechError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::MissingModel => {
                "Не найдена локальная модель. Укажите папку установленной модели."
            }
            Self::InvalidModel => "Не удалось открыть модель. Проверьте файлы модели.",
            Self::EngineUnavailable => {
                "Не удалось загрузить локальный движок Vosk. Проверьте установку."
            }
            Self::RecognitionFailed => "Не удалось распознать речь.",
        })
    }
}
impl std::error::Error for SpeechError {}

use libloading::os::windows::{
    Library, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
};
use std::ffi::{c_char, c_void, CStr, CString};
use SpeechError::*;

type Handle = *mut c_void;
type Release = unsafe extern "C" fn(Handle);
type ReadText = unsafe extern "C" fn(Handle) -> *const c_char;

struct Owned(Handle, Release);
impl Drop for Owned {
    fn drop(&mut self) {
        // Only constructed with non-null owned handles. The DLL outlives both handles.
        unsafe { (self.1)(self.0) }
    }
}

pub struct Vosk {
    model: Owned,
    new_recognizer: unsafe extern "C" fn(Handle, f32) -> Handle,
    free_recognizer: Release,
    accept: unsafe extern "C" fn(Handle, *const i16, i32) -> i32,
    result: ReadText,
    partial: ReadText,
    finish: ReadText,
    // Last field so the model's destructor runs before unloading the DLL.
    _library: Library,
}

impl Vosk {
    /// Runtime must point to the application's trusted Vosk 0.3.45 x64 DLLs,
    /// never to the selected model or a path supplied by a webview.
    pub fn open(runtime: &Path, model: &Path) -> Result<Self, SpeechError> {
        if !model.is_dir() {
            return Err(MissingModel);
        }
        if !model.join("am/final.mdl").is_file() || !model.join("conf/model.conf").is_file() {
            return Err(InvalidModel);
        }
        let path = CString::new(model.to_str().ok_or(InvalidModel)?).map_err(|_| InvalidModel)?;
        let dll = runtime
            .join("libvosk.dll")
            .canonicalize()
            .map_err(|_| EngineUnavailable)?;
        // Vosk C ABI. Resolve from a single library, limiting dependency search
        // to the trusted DLL directory and System32. Never look in the working directory.
        unsafe {
            let library = Library::load_with_flags(
                dll,
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
            .map_err(|_| EngineUnavailable)?;
            macro_rules! function {
                ($name:literal) => {
                    *library.get($name).map_err(|_| EngineUnavailable)?
                };
            }
            let log_level: unsafe extern "C" fn(i32) = function!(b"vosk_set_log_level");
            let load: unsafe extern "C" fn(*const c_char) -> Handle = function!(b"vosk_model_new");
            let release: Release = function!(b"vosk_model_free");
            log_level(-1);
            let model = load(path.as_ptr());
            if model.is_null() {
                return Err(InvalidModel);
            }
            let model = Owned(model, release);
            Ok(Self {
                model,
                new_recognizer: function!(b"vosk_recognizer_new"),
                free_recognizer: function!(b"vosk_recognizer_free"),
                accept: function!(b"vosk_recognizer_accept_waveform_s"),
                result: function!(b"vosk_recognizer_result"),
                partial: function!(b"vosk_recognizer_partial_result"),
                finish: function!(b"vosk_recognizer_final_result"),
                _library: library,
            })
        }
    }

    pub fn stream(&self) -> Result<VoskStream<'_>, SpeechError> {
        let handle = unsafe { (self.new_recognizer)(self.model.0, 16000.0) };
        if handle.is_null() {
            return Err(RecognitionFailed);
        }
        Ok(VoskStream {
            model: self,
            recognizer: Owned(handle, self.free_recognizer),
            confirmed: String::new(),
        })
    }
}

fn parse_segment(bytes: &[u8], key: &str) -> Result<String, SpeechError> {
    let data: serde_json::Value = serde_json::from_slice(bytes).map_err(|_| RecognitionFailed)?;
    // Vosk answers an empty partial result right after an endpoint with
    // `{"text": ""}` instead of `{"partial": ""}`; a missing segment key
    // means "nothing to say" and must not abort the dictation.
    Ok(data
        .get(key)
        .and_then(|value| value.as_str())
        .unwrap_or_default()
        .trim()
        .to_owned())
}

fn read_segment(rec: &Owned, read: ReadText, key: &str) -> Result<String, SpeechError> {
    // The recognizer owns the returned C string until the next API call.
    let json = unsafe { read(rec.0) };
    if json.is_null() {
        return Err(RecognitionFailed);
    }
    let bytes = unsafe { CStr::from_ptr(json) }.to_bytes();
    parse_segment(bytes, key)
}

fn append(text: &mut String, segment: &str) {
    if !segment.is_empty() {
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(segment);
    }
}

/// Decoder for one utterance. The borrow keeps the model and DLL alive until
/// the decoder is dropped.
pub struct VoskStream<'a> {
    model: &'a Vosk,
    recognizer: Owned,
    confirmed: String,
}

impl VoskStream<'_> {
    pub fn push(&mut self, samples: &[i16]) -> Result<(), SpeechError> {
        for chunk in samples.chunks(4000) {
            // The input is borrowed synchronously, length in i16 samples.
            match unsafe {
                (self.model.accept)(self.recognizer.0, chunk.as_ptr(), chunk.len() as i32)
            } {
                0 => (),
                1 => append(
                    &mut self.confirmed,
                    &read_segment(&self.recognizer, self.model.result, "text")?,
                ),
                _ => return Err(RecognitionFailed),
            }
        }
        Ok(())
    }

    pub fn preview(&self) -> Result<String, SpeechError> {
        let mut text = self.confirmed.clone();
        append(
            &mut text,
            &read_segment(&self.recognizer, self.model.partial, "partial")?,
        );
        Ok(text)
    }

    pub fn finish(mut self) -> Result<String, SpeechError> {
        append(
            &mut self.confirmed,
            &read_segment(&self.recognizer, self.model.finish, "text")?,
        );
        Ok(self.confirmed)
    }
}

impl SpeechEngine for Vosk {
    fn transcribe(&mut self, samples: &[i16]) -> Result<String, SpeechError> {
        let mut stream = self.stream()?;
        stream.push(samples)?;
        stream.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_segment, SpeechError};

    #[test]
    fn a_partial_result_without_partial_is_an_empty_segment() {
        // Vosk returns this shape right after an endpoint with no new speech.
        assert_eq!(parse_segment(br#"{"text": ""}"#, "partial"), Ok(String::new()));
        assert_eq!(parse_segment(br#"{"text": " hello "}"#, "text"), Ok("hello".into()));
        assert_eq!(parse_segment(br#"{"partial": "hi"}"#, "partial"), Ok("hi".into()));
        assert_eq!(
            parse_segment("{\"partial\": \"при\"}".as_bytes(), "partial"),
            Ok("при".into())
        );
        assert_eq!(parse_segment(b"not json", "partial"), Err(SpeechError::RecognitionFailed));
    }
}
pub mod vulkan;
