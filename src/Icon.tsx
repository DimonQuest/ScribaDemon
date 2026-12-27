const paths = {
  home: "M3 10 12 3 21 10V21H15V14H9V21H3Z",
  dictation: "M3 10v4m4-8v12m5-15v18m5-15v12m4-8v4",
  translate: "M2 5h12M8 3v2m4 0Q11 14 3 16M5 8q2 5 6 6m1 7 5-12 5 12m-8-4h6",
  models: "M2 7 12 2 22 7 12 12ZM2 12l10 5 10-5M2 17l10 5 10-5",
  mic: "M9 6a3 3 0 0 1 6 0v5a3 3 0 0 1-6 0ZM5 11a7 7 0 0 0 14 0m-7 7v3m-3 0h6",
  keys: "M2 5h20v14H2Zm4 4h.3m3.7 0h.3m3.7 0h.3m3.7 0h.3M7 15h10",
  dictionary: "M12 6Q8 3 2 5v14q6-2 10 1 4-3 10-1V5q-6-2-10 1v14",
  format: "M4 5h16M12 5v14M8 19h8",
  drafts: "M11 4H4v16h16v-7m-11 2 1-4 9-9 3 3-9 9Z",
  history: "M3 11a9 9 0 1 1 2 7m-3-12 1 5 5-1m4-3v5l3 2",
  api: "M7 7 2 12 7 17m10-10 5 5-5 5M14 4l-4 16",
  appearance: "M12 3a9 9 0 1 0 0 18c5 0-3-6 4-6 8 0 6-12-4-12ZM7 11h.5M10 7.5h.5M15 8h.5M18 11h.5",
  privacy: "M12 2 4 5v6q0 7 8 11 8-4 8-11V5Zm-4 9 3 3 5-5",
  diagnostics: "M2 13h5l3-9 4 16 3-7h5",
  about: "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0ZM12 11v5m0-9v.5",
  chip: "M5 5h14v14H5ZM9 9h6v6H9ZM9 2v3m6-3v3M9 19v3m6-3v3M2 9h3m-3 6h3m14-6h3m-3 6h3",
  arrow: "m9 6 6 6-6 6",
  power: "M12 2v9M7 5a9 9 0 1 0 10 0"
};
export function Icon({name}: {name: keyof typeof paths}) {
  return <svg aria-hidden="true" width="19" height="19" viewBox="0 0 24 24" fill="none"
    stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round">
    <path d={paths[name]} />
  </svg>;
}
