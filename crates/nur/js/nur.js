// nur.js — Nur UI uchun brauzer ko'prigi (Rust/WASM ↔ DOM).
// Rust faqat raqamli tugun ID'lari va UTF-8 baytlar yuboradi; bu fayl ularni DOM amallariga aylantiradi.

export async function start(wasmUrl) {
  const nodes = [null]; // 0 — "yo'q" degani
  const freeIds = [];
  const decoder = new TextDecoder();
  const encoder = new TextEncoder();
  let wasm;

  const buffer = () => wasm.memory.buffer;
  const str = (ptr, len) => decoder.decode(new Uint8Array(buffer(), ptr, len));
  const put = (s) => {
    const bytes = encoder.encode(s);
    const ptr = wasm.nur_alloc(bytes.length);
    new Uint8Array(buffer(), ptr, bytes.length).set(bytes);
    return [ptr, bytes.length];
  };
  const keep = (node) => {
    const id = freeIds.length ? freeIds.pop() : nodes.length;
    nodes[id] = node;
    return id;
  };
  // Ichkaridagi boshqaruv elementi bosishni "o'ziniki" qiladi (Flutter'dagi gesture arena).
  const INTERACTIVE = "button,input,select,textarea,a[href],label,[role=button],[role=switch]";
  const claimedBy = (event, el) => {
    const t = event.target;
    const owner = t && t.closest ? t.closest(INTERACTIVE) : null;
    return owner !== null && owner !== el && el.contains(owner);
  };
  const send = (callback, value, key, flags) => {
    const [vp, vl] = put(value);
    const [kp, kl] = put(key);
    wasm.nur_dispatch(callback, vp, vl, kp, kl, flags);
  };
  const dispatch = (callback, event, el) => {
    if (event.isComposing) return; // IME (masalan, kirill/xitoy) kiritish tugamagan
    const t = event.target ?? {};
    if (event.type.startsWith("pointer")) {
      // Sudrash: `value` — ko'rsatkich ostidagi `[data-key]` qator kaliti,
      // `key` — voqea sudrash dastagidan (`[data-drag-handle]`) boshlangan bo'lsa "handle".
      const handle = t.closest ? t.closest("[data-drag-handle]") : null;
      if (event.type === "pointerdown") {
        if (!handle || !el.contains(handle) || event.button > 0) return;
        el.setPointerCapture(event.pointerId);
        event.preventDefault();
      }
      const under = document.elementFromPoint(event.clientX, event.clientY);
      const row = under ? under.closest("[data-key]") : null;
      send(callback, row && el.contains(row) ? row.dataset.key : "", handle ? "handle" : "", 0);
      return;
    }
    if (t.type === "file") {
      // Fayl tanlandi: matnini o'qib, `value` = matn, `key` = fayl nomi.
      const file = t.files && t.files[0];
      t.value = ""; // o'sha faylni qayta tanlash ham voqea bersin
      if (file) file.text().then((text) => send(callback, text, file.name, 0), () => {});
      return;
    }
    const flags = (t.checked ? 1 : 0) | (claimedBy(event, el) ? 2 : 0);
    send(callback, typeof t.value === "string" ? t.value : "",
      typeof event.key === "string" ? event.key : "", flags);
  };
  let popCallback = 0;
  window.addEventListener("popstate", (e) => {
    if (popCallback) send(popCallback, e.state == null ? "" : String(e.state), location.hash, 0);
  });

  const nur = {
    create_element: (p, l) => keep(document.createElement(str(p, l))),
    create_text: (p, l) => keep(document.createTextNode(str(p, l))),
    set_text: (n, p, l) => { nodes[n].nodeValue = str(p, l); },
    set_attribute: (n, kp, kl, vp, vl) => nodes[n].setAttribute(str(kp, kl), str(vp, vl)),
    remove_attribute: (n, kp, kl) => nodes[n].removeAttribute(str(kp, kl)),
    set_property: (n, kp, kl, vp, vl) => {
      const key = str(kp, kl), value = str(vp, vl);
      if (nodes[n][key] !== value) nodes[n][key] = value; // kursor joyidan sakramasin
    },
    set_bool_property: (n, kp, kl, v) => { nodes[n][str(kp, kl)] = v !== 0; },
    set_style: (n, kp, kl, vp, vl) => nodes[n].style.setProperty(str(kp, kl), str(vp, vl)),
    append_child: (parent, child) => nodes[parent].appendChild(nodes[child]),
    insert_before: (parent, child, before) => nodes[parent].insertBefore(nodes[child], nodes[before]),
    remove: (n) => nodes[n].remove(),
    listen: (n, ep, el, callback) => {
      const type = str(ep, el);
      const target = nodes[n];
      target.addEventListener(type, (e) => {
        if (type === "submit") e.preventDefault();
        dispatch(callback, e, target);
      });
    },
    focus: (n) => {
      const el = nodes[n];
      queueMicrotask(() => el.isConnected && el.focus());
    },
    set_timeout: (ms, callback) => setTimeout(() => send(callback, "", "", 0), ms),
    history_push: (p, l, state, replace) => {
      const url = str(p, l) || location.pathname + location.search;
      if (replace) history.replaceState(state, "", url);
      else { history.pushState(state, "", url); scrollTo(0, 0); }
    },
    history_back: (steps) => history.go(-steps),
    location: (outLen) => {
      const [ptr, len] = put(location.hash);
      new DataView(buffer()).setUint32(outLen, len, true);
      return ptr;
    },
    history_listen: (callback) => { popCallback = callback; },
    save_file: (np, nl, mp, ml, cp, cl) => {
      const a = document.createElement("a");
      a.href = URL.createObjectURL(new Blob([str(cp, cl)], { type: str(mp, ml) }));
      a.download = str(np, nl);
      a.click();
      setTimeout(() => URL.revokeObjectURL(a.href), 1000);
    },
    set_title: (p, l) => { document.title = str(p, l); },
    today: (outLen) => {
      const d = new Date(), pad = (n) => String(n).padStart(2, "0");
      const [ptr, len] = put(`${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`);
      new DataView(buffer()).setUint32(outLen, len, true);
      return ptr;
    },
    release: (n) => { nodes[n] = null; freeIds.push(n); },
    query: (p, l) => {
      const el = document.querySelector(str(p, l));
      return el ? keep(el) : 0;
    },
    add_stylesheet: (p, l) => {
      const style = document.createElement("style");
      style.textContent = str(p, l);
      document.head.appendChild(style);
    },
    storage_get: (kp, kl, outLen) => {
      let value = null;
      try { value = localStorage.getItem(str(kp, kl)); } catch {}
      if (value === null) return 0;
      const [ptr, len] = put(value);
      new DataView(buffer()).setUint32(outLen, len, true);
      return ptr;
    },
    storage_set: (kp, kl, vp, vl) => {
      try { localStorage.setItem(str(kp, kl), str(vp, vl)); } catch {}
    },
    log: (level, p, l) => (level === 2 ? console.error : level === 1 ? console.warn : console.log)(str(p, l)),
  };

  const imports = { nur };
  let instance;
  try {
    ({ instance } = await WebAssembly.instantiateStreaming(fetch(wasmUrl), imports));
  } catch {
    const bytes = await (await fetch(wasmUrl)).arrayBuffer();
    ({ instance } = await WebAssembly.instantiate(bytes, imports));
  }
  wasm = instance.exports;
  wasm.nur_start();
}
