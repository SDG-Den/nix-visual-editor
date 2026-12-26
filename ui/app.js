const state = {
  files: [],
  file: null,
  model: null,
  nodesById: new Map(),
  overview: null,
  lock: null,
  tab: "structure",
  selectedId: null,
  editingId: null,
  status: "",
  statusError: false,
};

const $ = (sel) => document.querySelector(sel);

function el(tag, cls, text) {
  const node = document.createElement(tag);
  if (cls) node.className = cls;
  if (text !== undefined && text !== null) node.textContent = String(text);
  return node;
}

function setStatus(message, error = false) {
  state.status = message;
  state.statusError = error;
  const status = $("#status");
  if (status) {
    status.textContent = message;
    status.className = error ? "status-error" : "status-ok";
  }
}

async function api(path, options) {
  const response = await fetch(path, options);
  const text = await response.text();
  let data = null;
  try {
    data = text ? JSON.parse(text) : null;
  } catch {
    data = null;
  }
  if (!response.ok) {
    throw new Error(data && data.error ? data.error : text || `HTTP ${response.status}`);
  }
  return data;
}

function qs(params) {
  const query = new URLSearchParams(params).toString();
  return query ? `?${query}` : "";
}

async function init() {
  bindHeader();
  bindTabs();
  try {
    const result = await api("/api/files");
    state.files = result.files || [];
    renderFiles();
    const initial = state.files.includes("flake.nix") ? "flake.nix" : state.files[0];
    if (initial) await loadModel(initial);
  } catch (err) {
    setStatus(err.message, true);
  }
}

function bindHeader() {
  $("#undoBtn").addEventListener("click", async () => {
    if (!state.file) return;
    try {
      const model = await api("/api/undo", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ file: state.file }),
      });
      applyModel(model);
      setStatus("undo applied");
    } catch (err) {
      setStatus(err.message, true);
    }
  });
  $("#redoBtn").addEventListener("click", async () => {
    if (!state.file) return;
    try {
      const model = await api("/api/redo", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ file: state.file }),
      });
      applyModel(model);
      setStatus("redo applied");
    } catch (err) {
      setStatus(err.message, true);
    }
  });
}

function bindTabs() {
  document.querySelectorAll("#tabs button").forEach((button) => {
    button.addEventListener("click", async () => {
      await switchTab(button.dataset.tab);
    });
  });
}

async function switchTab(tab) {
  state.tab = tab;
  state.editingId = null;
  document.querySelectorAll("#tabs button").forEach((button) => {
    button.classList.toggle("active", button.dataset.tab === tab);
  });
  try {
    if (tab === "overview" && !state.overview) {
      state.overview = await api("/api/overview");
    }
    if (tab === "lock" && !state.lock) {
      state.lock = await api("/api/lock");
    }
  } catch (err) {
    setStatus(err.message, true);
  }
  renderView();
}

function renderFiles() {
  const list = $("#fileList");
  list.innerHTML = "";
  for (const file of state.files) {
    const li = el("li");
    const button = el("button", file === state.file ? "active" : "", file);
    button.draggable = true;
    button.addEventListener("click", () => loadModel(file));
    button.addEventListener("dragstart", (event) => {
      event.dataTransfer.setData("text/plain", file);
      event.dataTransfer.effectAllowed = "copy";
    });
    li.appendChild(button);
    list.appendChild(li);
  }
}

async function loadModel(file) {
  try {
    const model = await api(`/api/model${qs({ file })}`);
    state.file = file;
    state.overview = null;
    state.lock = null;
    state.editingId = null;
    applyModel(model);
    renderFiles();
    setStatus(`loaded ${file}`);
  } catch (err) {
    setStatus(err.message, true);
  }
}

function applyModel(model) {
  state.model = model;
  state.nodesById = new Map((model.nodes || []).map((node) => [node.id, node]));
  if (!state.nodesById.has(state.selectedId)) {
    state.selectedId = model.root;
  }
  $("#fileBadge").textContent = model.file;
  $("#hashBadge").textContent = model.hash;
  renderView();
  renderInspector();
}

function renderView() {
  const view = $("#view");
  view.innerHTML = "";
  if (!state.model) {
    view.appendChild(el("div", "empty", "No file loaded."));
    return;
  }
  if (state.tab === "structure") renderTree(view, false);
  else if (state.tab === "expression") renderTree(view, true);
  else if (state.tab === "overview") renderOverview(view);
  else if (state.tab === "lock") renderLock(view);
  else if (state.tab === "raw") renderRaw(view);
}

function renderTree(view, expressionMode) {
  if (state.model.diagnostics && state.model.diagnostics.length) {
    const diag = el("div", "card");
    const body = el("div", "card-body");
    for (const message of state.model.diagnostics) {
      body.appendChild(el("div", "edge status-error", message));
    }
    diag.appendChild(body);
    view.appendChild(diag);
  }
  const tree = el("div", "tree");
  const root = state.nodesById.get(state.model.root);
  if (!root) {
    tree.appendChild(el("div", "empty", "Root node missing."));
  } else {
    tree.appendChild(renderNode(root, expressionMode));
  }
  view.appendChild(tree);
}

function renderNode(node, expressionMode) {
  if (node.class === "container") return renderContainer(node, expressionMode);
  if (node.class === "field_row") return renderFieldRow(node, expressionMode);
  return renderExpression(node, expressionMode);
}

function selectNode(node) {
  state.selectedId = node.id;
  renderInspector();
  document.querySelectorAll(".node.selected").forEach((n) => n.classList.remove("selected"));
  const selected = document.getElementById(`node-${cssId(node.id)}`);
  if (selected) selected.classList.add("selected");
}

function cssId(id) {
  return String(id).replace(/[^a-zA-Z0-9_-]/g, "_");
}

function renderContainer(node, expressionMode) {
  const wrap = el("div", `node container ${node.kind === "virtual_container" ? "virtual" : "literal"}${node.is_leaf ? " leaf-panel" : ""}`);
  wrap.id = `node-${cssId(node.id)}`;
  if (node.id === state.selectedId) wrap.classList.add("selected");
  const header = el("div", "node-header");
  header.appendChild(el("span", "node-title", node.name || node.label || "root"));
  header.appendChild(el("span", "pill", node.kind));
  header.appendChild(el("span", node.is_leaf ? "pill good" : "pill", node.is_leaf ? "leaf panel" : "container"));
  if (node.attr_path && node.attr_path.length) {
    header.appendChild(el("span", "pill", node.attr_path.join(".")));
  }
  if (node.kind === "literal_attrset") {
    const add = el("button", "small", "+ field");
    add.addEventListener("click", async (event) => {
      event.stopPropagation();
      const name = window.prompt("New field name");
      if (!name) return;
      const value = window.prompt("Nix expression value");
      if (!value) return;
      try {
        const model = await api("/api/add_field", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({
            file: state.file,
            base_hash: state.model.hash,
            container_id: node.id,
            name,
            value,
          }),
        });
        applyModel(model);
        setStatus(`added field ${name}`);
      } catch (err) {
        setStatus(err.message, true);
      }
    });
    header.appendChild(add);
  }
  header.addEventListener("click", () => selectNode(node));
  wrap.appendChild(header);
  if (node.comments && node.comments.length) {
    for (const comment of node.comments) wrap.appendChild(el("div", "comment", comment));
  }
  const children = el("div", "node-children");
  const childIds = node.children || [];
  for (const childId of childIds) {
    const child = state.nodesById.get(childId);
    if (!child) continue;
    if (expressionMode) {
      children.appendChild(renderNode(child, true));
    } else if (child.class === "container" || child.class === "field_row") {
      children.appendChild(renderNode(child, false));
    }
  }
  if (!children.childElementCount) {
    children.appendChild(el("div", "empty", "(empty)"));
  }
  wrap.appendChild(children);
  return wrap;
}

function renderFieldRow(node, expressionMode) {
  const wrap = el("div", "node field-row");
  wrap.id = `node-${cssId(node.id)}`;
  if (node.id === state.selectedId) wrap.classList.add("selected");
  const header = el("div", "node-header");
  header.appendChild(el("span", "node-title", node.name || node.label || "(field)"));
  if (node.value_kind) header.appendChild(el("span", "pill accent", node.value_kind));
  if (node.source_form) header.appendChild(el("span", "pill", node.source_form));
  if (node.editable) {
    const edit = el("button", "small", state.editingId === node.id ? "Editing" : "Edit");
    edit.addEventListener("click", (event) => {
      event.stopPropagation();
      state.editingId = state.editingId === node.id ? null : node.id;
      renderView();
    });
    header.appendChild(edit);
    const remove = el("button", "small danger", "Delete");
    remove.addEventListener("click", async (event) => {
      event.stopPropagation();
      if (!window.confirm(`Delete field ${node.name || node.label}?`)) return;
      try {
        const model = await api("/api/delete_field", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({
            file: state.file,
            base_hash: state.model.hash,
            field_id: node.id,
          }),
        });
        applyModel(model);
        setStatus(`deleted field ${node.name || node.label}`);
      } catch (err) {
        setStatus(err.message, true);
      }
    });
    header.appendChild(remove);
  }
  header.addEventListener("click", () => selectNode(node));
  wrap.appendChild(header);
  for (const comment of node.comments || []) {
    wrap.appendChild(el("div", "comment", comment));
  }
  if (node.editable) {
    wrap.addEventListener("dragover", (event) => {
      event.preventDefault();
      wrap.classList.add("drag-over");
    });
    wrap.addEventListener("dragleave", () => wrap.classList.remove("drag-over"));
    wrap.addEventListener("drop", async (event) => {
      event.preventDefault();
      wrap.classList.remove("drag-over");
      const target = event.dataTransfer.getData("text/plain");
      if (!target) return;
      const replacement = relativePath(state.file, target);
      try {
        const model = await api("/api/edit", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({
            file: state.file,
            base_hash: state.model.hash,
            field_id: node.id,
            replacement,
          }),
        });
        applyModel(model);
        setStatus(`dropped path into ${node.name || node.label}`);
      } catch (err) {
        setStatus(err.message, true);
      }
    });
  }
  if (state.editingId === node.id) {
    const box = el("div", "edit-box");
    const textarea = el("textarea");
    textarea.value = node.value_text || "";
    const actions = el("div", "edit-actions");
    const apply = el("button", "primary", "Apply edit");
    const cancel = el("button", "", "Cancel");
    apply.addEventListener("click", async () => {
      try {
        const model = await api("/api/edit", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({
            file: state.file,
            base_hash: state.model.hash,
            field_id: node.id,
            replacement: textarea.value,
          }),
        });
        state.editingId = null;
        applyModel(model);
        setStatus(`edited ${node.id}`);
      } catch (err) {
        setStatus(err.message, true);
      }
    });
    cancel.addEventListener("click", () => {
      state.editingId = null;
      renderView();
    });
    actions.appendChild(apply);
    actions.appendChild(cancel);
    box.appendChild(textarea);
    box.appendChild(actions);
    wrap.appendChild(box);
  } else {
    const value = el("pre", "field-value", node.value_text || "");
    wrap.appendChild(value);
  }
  if (expressionMode) {
    for (const childId of node.children || []) {
      const child = state.nodesById.get(childId);
      if (!child) continue;
      const childWrap = el("div", "node-children");
      childWrap.appendChild(renderNode(child, true));
      wrap.appendChild(childWrap);
    }
  }
  return wrap;
}

function relativePath(fromFile, targetFile) {
  const fromParts = (fromFile || "").split("/").slice(0, -1).filter(Boolean);
  const targetParts = (targetFile || "").split("/").filter(Boolean);
  let common = 0;
  while (
    common < fromParts.length &&
    common < targetParts.length &&
    fromParts[common] === targetParts[common]
  ) {
    common += 1;
  }
  const up = fromParts.slice(common).map(() => "..");
  const down = targetParts.slice(common);
  const parts = [...up, ...down];
  const joined = parts.join("/");
  if (joined.startsWith("../") || joined === "..") return joined;
  return `./${joined || "flake.nix"}`;
}

function renderExpression(node, expressionMode) {
  const wrap = el("div", "node expression");
  wrap.id = `node-${cssId(node.id)}`;
  if (node.id === state.selectedId) wrap.classList.add("selected");
  const header = el("div", "node-header");
  header.appendChild(el("span", "node-title", node.label || node.kind));
  header.appendChild(el("span", "pill accent", node.kind));
  if (node.value_kind) header.appendChild(el("span", "pill", node.value_kind));
  if (node.source_form) header.appendChild(el("span", "pill", node.source_form));
  if (node.params && node.params.length) {
    header.appendChild(el("span", "pill", `params: ${node.params.join(", ")}`));
  }
  header.addEventListener("click", () => selectNode(node));
  wrap.appendChild(header);
  const children = el("div", "node-children");
  for (const childId of node.children || []) {
    const child = state.nodesById.get(childId);
    if (!child) continue;
    children.appendChild(renderNode(child, true));
  }
  if (children.childElementCount) wrap.appendChild(children);
  return wrap;
}

function renderOverview(view) {
  const data = state.overview;
  if (!data) {
    view.appendChild(el("div", "empty", "No overview loaded."));
    return;
  }
  const split = el("div", "split");
  const files = el("div", "card");
  files.appendChild(el("h3", "", "Files"));
  const filesBody = el("div", "card-body");
  for (const node of data.nodes || []) {
    const row = el("div", "edge");
    row.appendChild(el("span", "pill accent", node.kind));
    row.append(" ");
    const link = el("button", "small", node.path);
    link.addEventListener("click", () => loadModel(node.path));
    row.appendChild(link);
    filesBody.appendChild(row);
  }
  files.appendChild(filesBody);
  split.appendChild(files);

  const edges = el("div", "card");
  edges.appendChild(el("h3", "", "Connections"));
  const edgesBody = el("div", "card-body");
  for (const edge of data.edges || []) {
    const row = el("div", "edge" + (edge.unresolved ? " status-error" : ""));
    row.textContent = `${edge.source} -> ${edge.target} (${edge.kind}${edge.unresolved ? ", unresolved" : ""})`;
    edgesBody.appendChild(row);
  }
  if (!(data.edges || []).length) edgesBody.appendChild(el("div", "empty", "(no edges)"));
  edges.appendChild(edgesBody);
  split.appendChild(edges);
  view.appendChild(split);
}

function renderLock(view) {
  const data = state.lock;
  if (!data) {
    view.appendChild(el("div", "empty", "No lock data loaded."));
    return;
  }
  const summary = el("div", "card");
  summary.appendChild(el("h3", "", "flakes.lock"));
  const summaryBody = el("div", "card-body");
  summaryBody.appendChild(el("div", "edge", `version: ${data.version ?? "unknown"}`));
  summaryBody.appendChild(el("div", "edge", `root: ${data.root ?? "unknown"}`));
  for (const diag of data.diagnostics || []) summaryBody.appendChild(el("div", "edge status-error", diag));
  summary.appendChild(summaryBody);
  view.appendChild(summary);
  const split = el("div", "split");
  const nodes = el("div", "card");
  nodes.appendChild(el("h3", "", "Nodes"));
  const nodesBody = el("div", "card-body");
  for (const node of data.nodes || []) {
    const details = el("details");
    const summaryEl = el("summary", "", `${node.label || node.id} (${node.kind})`);
    details.appendChild(summaryEl);
    const pre = el("pre");
    pre.textContent = JSON.stringify({ original: node.original, locked: node.locked, inputs: node.inputs }, null, 2);
    details.appendChild(pre);
    nodesBody.appendChild(details);
  }
  nodes.appendChild(nodesBody);
  split.appendChild(nodes);
  const edges = el("div", "card");
  edges.appendChild(el("h3", "", "Input edges"));
  const edgesBody = el("div", "card-body");
  for (const edge of data.edges || []) {
    edgesBody.appendChild(el("div", "edge", `${edge.source} -> ${edge.target} (${edge.label || edge.kind})`));
  }
  edges.appendChild(edgesBody);
  split.appendChild(edges);
  view.appendChild(split);
}

function renderRaw(view) {
  const wrap = el("div", "card");
  wrap.appendChild(el("h3", "", state.model.file));
  const body = el("div", "card-body");
  const textarea = el("textarea", "raw-editor");
  textarea.value = state.model.source || "";
  textarea.rows = 28;
  const actions = el("div", "edit-actions");
  const apply = el("button", "primary", "Apply raw edit");
  apply.addEventListener("click", async () => {
    try {
      const model = await api("/api/raw", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          file: state.file,
          base_hash: state.model.hash,
          source: textarea.value,
        }),
      });
      state.overview = null;
      state.lock = null;
      applyModel(model);
      setStatus("raw edit applied");
    } catch (err) {
      setStatus(err.message, true);
    }
  });
  actions.appendChild(apply);
  body.appendChild(textarea);
  body.appendChild(actions);
  wrap.appendChild(body);
  view.appendChild(wrap);
}

function renderInspector() {
  const body = $("#inspectorBody");
  body.innerHTML = "";
  const node = state.nodesById.get(state.selectedId);
  if (!node) {
    body.appendChild(el("div", "muted", "Select an item."));
    return;
  }
  const table = el("table", "inspector-table");
  const addRow = (key, value) => {
    if (value === undefined || value === null || value === "") return;
    const tr = el("tr");
    tr.appendChild(el("td", "", key));
    tr.appendChild(el("td", "mono", String(value)));
    table.appendChild(tr);
  };
  addRow("id", node.id);
  addRow("class", node.class);
  addRow("kind", node.kind);
  addRow("name", node.name);
  addRow("attr_path", (node.attr_path || []).join("."));
  addRow("span", `${node.span.start}..${node.span.end}`);
  if (node.key_span) addRow("key span", `${node.key_span.start}..${node.key_span.end}`);
  if (node.value_span) addRow("value span", `${node.value_span.start}..${node.value_span.end}`);
  if (node.is_leaf !== null && node.is_leaf !== undefined) addRow("is_leaf", node.is_leaf);
  if (node.value_kind) addRow("value_kind", node.value_kind);
  if (node.source_form) addRow("source_form", node.source_form);
  if (node.params) addRow("params", node.params.join(", "));
  addRow("editable", node.editable);
  body.appendChild(table);

  if (node.comments && node.comments.length) {
    const section = el("div", "inspector-section");
    section.appendChild(el("h3", "", "Comments"));
    for (const comment of node.comments) section.appendChild(el("div", "comment", comment));
    body.appendChild(section);
  }
  if (node.diagnostics && node.diagnostics.length) {
    const section = el("div", "inspector-section");
    section.appendChild(el("h3", "", "Diagnostics"));
    for (const diag of node.diagnostics) section.appendChild(el("div", "edge status-error", diag));
    body.appendChild(section);
  }
  const previewSection = el("div", "inspector-section");
  previewSection.appendChild(el("h3", "", "Source slice"));
  const span = node.value_span || node.span;
  const source = state.model.source || "";
  const pre = el("pre");
  pre.textContent = source.slice(span.start, span.end);
  previewSection.appendChild(pre);
  body.appendChild(previewSection);
}

init();
