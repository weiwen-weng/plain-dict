import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";

type MddView = {
  path: string;
  fileName: string;
  missing: boolean;
  error: string | null;
};

type DictionaryView = {
  id: string;
  title: string;
  mdxPath: string;
  enabled: boolean;
  missing: boolean;
  error: string | null;
  entryCount: number | null;
  mddFiles: MddView[];
};

type LibraryView = {
  dictionaries: DictionaryView[];
  history: string[];
};

type Suggestion = {
  word: string;
};

type LookupHit = {
  dictionaryId: string;
  dictionaryTitle: string;
  headword: string;
  entryPath: string;
};

type LookupResult = {
  query: string;
  hits: LookupHit[];
};

const searchInput = document.querySelector<HTMLInputElement>("#search-input")!;
const searchForm = document.querySelector<HTMLFormElement>("#search-form")!;
const backBtn = document.querySelector<HTMLButtonElement>("#back-btn")!;
const forwardBtn = document.querySelector<HTMLButtonElement>("#forward-btn")!;
const importBtn = document.querySelector<HTMLButtonElement>("#import-btn")!;
const emptyImportBtn = document.querySelector<HTMLButtonElement>("#empty-import-btn")!;
const dictionaryList = document.querySelector<HTMLDivElement>("#dictionary-list")!;
const historyList = document.querySelector<HTMLDivElement>("#history-list")!;
const suggestionList = document.querySelector<HTMLDivElement>("#suggestion-list")!;
const emptyState = document.querySelector<HTMLDivElement>("#empty-state")!;
const readyState = document.querySelector<HTMLDivElement>("#ready-state")!;
const resultState = document.querySelector<HTMLDivElement>("#result-state")!;
const resultWord = document.querySelector<HTMLHeadingElement>("#result-word")!;
const resultMeta = document.querySelector<HTMLParagraphElement>("#result-meta")!;
const resultList = document.querySelector<HTMLDivElement>("#result-list")!;
const statusLine = document.querySelector<HTMLElement>("#status-line")!;
const clearHistoryBtn = document.querySelector<HTMLButtonElement>("#clear-history-btn")!;

let library: LibraryView = { dictionaries: [], history: [] };
let suggestions: Suggestion[] = [];
let activeSuggestion = -1;
let navStack: string[] = [];
let navIndex = -1;
let suggestTimer = 0;
let currentQuery = "";

function setStatus(message: string) {
  statusLine.textContent = message;
}

function updateNavButtons() {
  backBtn.disabled = navIndex <= 0;
  forwardBtn.disabled = navIndex < 0 || navIndex >= navStack.length - 1;
}

function renderLibrary() {
  const hasDictionaries = library.dictionaries.length > 0;
  emptyState.classList.toggle("hidden", hasDictionaries || currentQuery.length > 0);
  readyState.classList.toggle("hidden", !hasDictionaries || currentQuery.length > 0);
  if (!hasDictionaries) {
    dictionaryList.innerHTML = `<p class="muted">No dictionaries imported.</p>`;
  } else {
    dictionaryList.innerHTML = library.dictionaries
      .map((dict) => {
        const mddRows = dict.mddFiles
          .map(
            (file) => `
              <div class="mdd-row">
                <span class="${file.error ? "error-text" : ""}">${escapeHtml(file.fileName)}</span>
                <button type="button" data-detach="${escapeHtml(dict.id)}" data-path="${escapeHtml(file.path)}">Detach</button>
              </div>`,
          )
          .join("");
        return `
          <article class="dict-card">
            <label class="dict-title">
              <input type="checkbox" data-enable="${escapeHtml(dict.id)}" ${dict.enabled ? "checked" : ""} />
              <span>
                <strong>${escapeHtml(dict.title)}</strong>
                <span class="dict-meta">${dict.entryCount ?? 0} entries</span>
                ${dict.error ? `<div class="error-text">${escapeHtml(dict.error)}</div>` : ""}
              </span>
            </label>
            <div class="dict-actions">
              <button type="button" data-attach="${escapeHtml(dict.id)}">Attach MDD</button>
              <button type="button" data-remove="${escapeHtml(dict.id)}">Remove</button>
            </div>
            ${mddRows}
          </article>`;
      })
      .join("");
  }

  historyList.innerHTML = library.history.length
    ? library.history
        .map(
          (word) =>
            `<button type="button" class="history-item" data-history="${escapeHtml(word)}">${escapeHtml(word)}</button>`,
        )
        .join("")
    : `<p class="muted">No lookups yet.</p>`;
}

function renderSuggestions() {
  if (!suggestions.length) {
    suggestionList.innerHTML = `<p class="muted">Type to see matching headwords.</p>`;
    return;
  }
  suggestionList.innerHTML = suggestions
    .map(
      (item, index) =>
        `<button type="button" class="suggestion-item${index === activeSuggestion ? " active" : ""}" data-suggest="${escapeHtml(item.word)}">${escapeHtml(item.word)}</button>`,
    )
    .join("");
}

function renderResult(result: LookupResult) {
  currentQuery = result.query;
  emptyState.classList.add("hidden");
  readyState.classList.add("hidden");
  resultState.classList.remove("hidden");
  resultWord.textContent = result.query;
  resultMeta.textContent = result.hits.length
    ? `${result.hits.length} dictionar${result.hits.length === 1 ? "y" : "ies"}`
    : "No matching entry in the enabled dictionaries.";

  if (!result.hits.length) {
    resultList.innerHTML = `<p class="muted">Try another spelling or enable a dictionary.</p>`;
    return;
  }

  resultList.innerHTML = result.hits
    .map((hit) => {
      const src = convertFileSrc(hit.entryPath, "dict");
      return `
        <details class="dict-result" open>
          <summary>${escapeHtml(hit.dictionaryTitle)} · ${escapeHtml(hit.headword)}</summary>
          <iframe
            title="${escapeHtml(hit.dictionaryTitle)}"
            sandbox="allow-scripts allow-same-origin"
            src="${escapeHtml(src)}"
          ></iframe>
        </details>`;
    })
    .join("");
}

async function refreshLibrary() {
  library = await invoke<LibraryView>("list_library");
  renderLibrary();
  const enabled = library.dictionaries.filter((dict) => dict.enabled && !dict.missing).length;
  setStatus(`${enabled} enabled dictionar${enabled === 1 ? "y" : "ies"}`);
}

async function runSuggest(query: string) {
  suggestions = query.trim()
    ? await invoke<Suggestion[]>("suggest", { query })
    : [];
  activeSuggestion = suggestions.length ? 0 : -1;
  renderSuggestions();
}

async function lookupWord(word: string, pushHistory = true) {
  const query = word.trim();
  if (!query) {
    return;
  }
  searchInput.value = query;
  const result = await invoke<LookupResult>("lookup", { query });
  renderResult(result);
  library = await invoke<LibraryView>("record_history", { query });
  renderLibrary();
  if (pushHistory) {
    navStack = navStack.slice(0, navIndex + 1);
    if (navStack[navStack.length - 1] !== query) {
      navStack.push(query);
      navIndex = navStack.length - 1;
    }
  }
  updateNavButtons();
  setStatus(`Looked up “${query}”`);
}

async function importDictionary() {
  const selected = await open({
    multiple: false,
    filters: [{ name: "MDict dictionary", extensions: ["mdx"] }],
  });
  if (!selected || Array.isArray(selected)) {
    return;
  }
  try {
    library = await invoke<LibraryView>("import_mdx", { path: selected });
    renderLibrary();
    setStatus("Dictionary imported.");
  } catch (error) {
    setStatus(String(error));
  }
}

async function attachResources(dictionaryId: string) {
  const selected = await open({
    multiple: true,
    filters: [{ name: "MDict resources", extensions: ["mdd"] }],
  });
  if (!selected) {
    return;
  }
  const paths = Array.isArray(selected) ? selected : [selected];
  try {
    library = await invoke<LibraryView>("attach_mdd", { dictionaryId, paths });
    renderLibrary();
    setStatus("Resource files attached.");
    if (currentQuery) {
      await lookupWord(currentQuery, false);
    }
  } catch (error) {
    setStatus(String(error));
  }
}

function escapeHtml(value: string) {
  return value
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

window.addEventListener("DOMContentLoaded", async () => {
  searchInput.focus();
  updateNavButtons();
  renderSuggestions();
  try {
    await refreshLibrary();
  } catch (error) {
    setStatus(String(error));
  }

  searchForm.addEventListener("submit", (event) => {
    event.preventDefault();
    const chosen =
      activeSuggestion >= 0 && suggestions[activeSuggestion]
        ? suggestions[activeSuggestion].word
        : searchInput.value;
    void lookupWord(chosen);
  });

  searchInput.addEventListener("input", () => {
    window.clearTimeout(suggestTimer);
    suggestTimer = window.setTimeout(() => {
      void runSuggest(searchInput.value);
    }, 120);
  });

  searchInput.addEventListener("keydown", (event) => {
    if (event.key === "ArrowDown") {
      event.preventDefault();
      if (!suggestions.length) return;
      activeSuggestion = Math.min(activeSuggestion + 1, suggestions.length - 1);
      renderSuggestions();
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      if (!suggestions.length) return;
      activeSuggestion = Math.max(activeSuggestion - 1, 0);
      renderSuggestions();
    } else if (event.key === "Escape") {
      searchInput.value = "";
      suggestions = [];
      activeSuggestion = -1;
      renderSuggestions();
    }
  });

  backBtn.addEventListener("click", () => {
    if (navIndex <= 0) return;
    navIndex -= 1;
    updateNavButtons();
    void lookupWord(navStack[navIndex], false);
  });

  forwardBtn.addEventListener("click", () => {
    if (navIndex >= navStack.length - 1) return;
    navIndex += 1;
    updateNavButtons();
    void lookupWord(navStack[navIndex], false);
  });

  importBtn.addEventListener("click", () => void importDictionary());
  emptyImportBtn.addEventListener("click", () => void importDictionary());
  clearHistoryBtn.addEventListener("click", async () => {
    library = await invoke<LibraryView>("clear_history");
    renderLibrary();
  });

  dictionaryList.addEventListener("click", (event) => {
    const target = event.target as HTMLElement;
    const attachId = target.getAttribute("data-attach");
    const removeId = target.getAttribute("data-remove");
    const detachId = target.getAttribute("data-detach");
    if (attachId) void attachResources(attachId);
    if (removeId) {
      void invoke<LibraryView>("remove_dictionary", { dictionaryId: removeId }).then((view) => {
        library = view;
        renderLibrary();
      });
    }
    if (detachId) {
      const path = target.getAttribute("data-path") ?? "";
      void invoke<LibraryView>("detach_mdd", { dictionaryId: detachId, mddPath: path }).then(
        (view) => {
          library = view;
          renderLibrary();
        },
      );
    }
  });

  dictionaryList.addEventListener("change", (event) => {
    const target = event.target as HTMLInputElement;
    const dictionaryId = target.getAttribute("data-enable");
    if (!dictionaryId) return;
    void invoke<LibraryView>("set_dictionary_enabled", {
      dictionaryId,
      enabled: target.checked,
    }).then((view) => {
      library = view;
      renderLibrary();
      if (currentQuery) void lookupWord(currentQuery, false);
    });
  });

  historyList.addEventListener("click", (event) => {
    const target = event.target as HTMLElement;
    const word = target.getAttribute("data-history");
    if (word) void lookupWord(word);
  });

  suggestionList.addEventListener("click", (event) => {
    const target = event.target as HTMLElement;
    const word = target.getAttribute("data-suggest");
    if (word) void lookupWord(word);
  });

  window.addEventListener("keydown", (event) => {
    if ((event.ctrlKey || event.metaKey) && (event.key === "l" || event.key === "f")) {
      event.preventDefault();
      searchInput.focus();
      searchInput.select();
    } else if (event.altKey && event.key === "ArrowLeft") {
      event.preventDefault();
      backBtn.click();
    } else if (event.altKey && event.key === "ArrowRight") {
      event.preventDefault();
      forwardBtn.click();
    }
  });

  window.addEventListener("message", (event) => {
    const data = event.data as { type?: string; word?: string };
    if (data?.type === "plain-dict-lookup" && data.word) {
      void lookupWord(data.word);
    }
  });
});
