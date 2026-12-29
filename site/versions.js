const release = document.getElementById("engine-release");
const samples = document.getElementById("samples-build");

async function readJson(url) {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`Version request failed (${response.status})`);
  return response.json();
}

readJson("https://api.github.com/repos/bustagames/rgine/releases/latest").then(({tag_name: tag}) => {
  if (typeof tag === "string" && /^v\d+\.\d+\.\d+(?:\+[a-f0-9]+)?$/.test(tag)) {
    release.textContent = tag.slice(1).split("+")[0];
    release.title = tag.slice(1);
    release.href = `https://github.com/bustagames/rgine/releases/tag/${encodeURIComponent(tag)}`;
  }
}).catch(() => {}); // The page shows the last documented release while offline.

readJson("play/project.json").then(({versionLabel}) => {
  if (typeof versionLabel === "string" && versionLabel.trim()) {
    delete samples.dataset.l10n; // A version needs no translation.
    samples.textContent = versionLabel.trim().replace(/^rgine\s+/i, "");
  }
}).catch(() => {}); // The player still displays its own build label.
