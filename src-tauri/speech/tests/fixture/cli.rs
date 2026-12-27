use std::io::Read;
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let mut wav = Vec::new();
    std::io::stdin().read_to_end(&mut wav).unwrap();
    assert_eq!(&wav[..4], b"RIFF");
    assert_eq!(&wav[44..], &[0x34, 0x12, 0xfa, 0xff]);
    assert_eq!(
        args[0..6],
        [
            "--model",
            args[1].as_str(),
            "--language",
            "auto",
            "--no-timestamps",
            "-"
        ]
    );
    assert!(args[1].ends_with("Cargo.toml"));
    assert_eq!(args[6], "--device");
    match args[7].as_str() {
        "0" | "2" => eprintln!("whisper_backend_init_gpu: using Vulkan{} backend", args[7]),
        "3" => std::process::exit(1),
        _ => eprintln!("whisper_backend_init_gpu: using CPU backend"),
    }
    println!("local {}", args[7]);
}
