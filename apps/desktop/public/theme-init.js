try {
  var saved = localStorage.getItem("sounddrop-theme");
  var meta = document.querySelector('meta[name="color-scheme"]');
  if (saved === "light" || saved === "dark") {
    document.documentElement.setAttribute("data-theme", saved);
    if (meta) meta.setAttribute("content", saved);
  } else {
    document.documentElement.setAttribute("data-theme", "dark");
    if (meta) meta.setAttribute("content", "dark light");
  }
} catch (_) {
  // Ignore storage access errors
}
