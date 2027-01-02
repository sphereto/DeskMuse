// Line icons on a 24 by 24 grid, drawn by Icon.svelte.
export const PATHS = {
  grip: "M9 6h.01M9 12h.01M9 18h.01M15 6h.01M15 12h.01M15 18h.01",
  mic: "M12 3a3 3 0 0 0-3 3v5a3 3 0 0 0 6 0V6a3 3 0 0 0-3-3zM5 11a7 7 0 0 0 14 0M12 18v3",
  history: "M3 12a9 9 0 1 0 3-6.7L3 8M3 3v5h5M12 7v5l3 2",
  search: "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14M16 16l4.5 4.5",
  send: "M12 19V5M6 11l6-6 6 6",
  close: "M6 6l12 12M18 6 6 18",
  chat: "M21 12a8 8 0 0 1-8 8H4l2-3a8 8 0 1 1 15-5z",
  plans: "M5 5h14v15H5zM5 10h14M9 3v4M15 3v4",
  speaker: "M4 9v6h4l5 4V5L8 9zM16 9a4 4 0 0 1 0 6",
  muted: "M4 9v6h4l5 4V5L8 9zM17 9l5 6M22 9l-5 6",
  more: "M6 12h.01M12 12h.01M18 12h.01",
  dots: "M12 6h.01M12 12h.01M12 18h.01",
  pause: "M9 6v12M15 6v12",
  play: "M8 5.5v13l10.5-6.5z",
  settings: "M4 7h10M18 7h2M4 17h2M10 17h10M16 5v4M8 15v4",
  hide: "M3 3l18 18M10 6c7-1 11 6 11 6a18 18 0 0 1-3 3M14 18c-7 1-11-6-11-6a18 18 0 0 1 4-4",
  quit: "M12 3v9M7 6a8 8 0 1 0 10 0",
  back: "M11 6l-6 6 6 6M5 12h14",
};

export type IconName = keyof typeof PATHS;
