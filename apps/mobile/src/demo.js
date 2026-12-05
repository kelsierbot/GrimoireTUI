// The browser demo implements the same file commands as the native phone service.
(() => {
  if (window.__TAURI__?.core?.invoke) return;
  const FRONT = 'title: "Gravel"\npov:\nstatus: draft\nsynopsis:\ntarget: 1500';
  const demoScenes = [
    {
      front: FRONT,
      path: "manuscript/01-Act-One/01-Chapter-One/01-Gravel.md",
      title: "Gravel",
      place: "Act One › Chapter One",
      text: "The road out of the valley was gravel for the first three miles, and Kaelen counted every one of them under her boots.\n\nShe had been told the ferry left at dawn. She had not been told that dawn, this far north, was a rumour the sky spread for an hour before it committed to anything.\n",
    },
    {
      path: "manuscript/01-Act-One/01-Chapter-One/02-Tide.md",
      title: "Tide",
      place: "Act One › Chapter One",
      text: "The tide was out, and the boats sat in the mud like things that had been dropped rather than moored.\n",
    },
    {
      path: "manuscript/02-Act-Two/14-Chapter-Fourteen/02-The-Crossing.md",
      title: "The Crossing",
      place: "Act Two › Chapter Fourteen",
      text: "Kaelen Voss had crossed water before. Never water that argued back.\n\nThe ferryman took her coin without looking at it, which told her the coin did not matter, which told her something else entirely about what would be asked for instead.\n",
    },
    {
      path: "manuscript/02-Act-Two/14-Chapter-Fourteen/03-Ash.md",
      title: "Ash",
      place: "Act Two › Chapter Fourteen",
      text: "",
    },
  ];

  const STORE_KEY = "grimoire-pocket-demo";
  const crossing = "/books/the-crossing";
  const ferryman = "/books/ferryman";
  const saved = load();
  const shelf = Array.isArray(saved) || !saved ? {
    [crossing]: {title:"The Crossing", scenes:Array.isArray(saved) ? saved : demoScenes},
    [ferryman]: {title:"Notes on the Ferryman", scenes:[{title:"The Ledger", place:"Notes", path:ferryman+"/manuscript/01-Ledger.md",text:"At dusk the ferryman counted the empty seats."}]}
  } : saved;
  function summary(path) {
    const {title,scenes}=shelf[path];
    const live=scenes.filter(s=>!s.conflict_copy);
    return {title,path,words:live.reduce((n,s)=>n+words(s.text),0),scenes:live.length,conflict_copies:scenes.length-live.length};
  }

  function load() {
    try {
      const raw = localStorage.getItem(STORE_KEY);
      return raw ? JSON.parse(raw) : null;
    } catch { return null; }
  }
  function persist() {
    try { localStorage.setItem(STORE_KEY, JSON.stringify(shelf)); } catch { /* private window */ }
  }

  const words = t => (t.split(/\s+/).filter(Boolean)).length;
  const stamp = t => ({ len: t.length, hash: t.length * 31 + t.charCodeAt(0) || 0, existed: true });
  const same = (a, b) => a && b && a.len === b.len && a.hash === b.hash;

  /* the demo's stand-in for a phone's folders */
  const demoFolders = {
    "/storage/emulated/0/Documents": [
      { name: "Vault", path: "/storage/emulated/0/Documents/Vault", books: 0, vault: true },
      { name: "Scans", path: "/storage/emulated/0/Documents/Scans", books: 0, vault: false },
    ],
    "/storage/emulated/0/Documents/Vault": [
      { name: "Novels", path: "/storage/emulated/0/Documents/Vault/Novels", books: 1, vault: false },
      { name: "Daily", path: "/storage/emulated/0/Documents/Vault/Daily", books: 0, vault: false },
    ],
  };

  /* the demo's stand-in for resume.md */
  let place_ = { root: "/data/data/grimoire/Books", scene: demoScenes[1].path, line: 0, column: 0, book:crossing, when: "Thursday 18 September, 9:41 pm" };

  const mock = {
    books: async () => Object.keys(shelf).map(summary),
    outline: async ({book}) => ({
      ...summary(book),
      scenes:shelf[book].scenes.map(s => ({title:s.title,place:s.place,path:s.path,words:words(s.text),conflict_copy:!!s.conflict_copy})),
    }),
    create_book: async ({name}) => {
      const path="/books/"+encodeURIComponent(name);
      if(shelf[path]) throw Error("Choose an unused name");
      shelf[path]={title:name,scenes:[{title:"Scene One",place:"Chapter One",path:path+"/manuscript/01-Scene-One.md",text:""}]};
      persist(); return summary(path);
    },
    read_scene: async ({ book, path }) => {
      const scenes=shelf[book].scenes;
      const s = scenes.find(s => s.path === path);
      return { path, title: s.title, text: s.text, front: s.front ?? null, seen: stamp(s.text) };
    },
    save_scene: async ({ book, path, text, front, seen }) => {
      const scenes=shelf[book].scenes;
      const s = scenes.find(s => s.path === path);
      if (!same(stamp(s.text), seen)) {
        // the real backend parks this device's words beside the scene before
        // it refuses; the demo does the same so the outline tells the truth
        const kept = path.replace(/\.md$/, " (from this phone).md");
        if (!scenes.some(x => x.path === kept)) {
          scenes.push({ ...s, path: kept, title: `${s.title} (from this phone)`, text, conflict_copy: true });
          persist();
        }
        return { result: "conflict", theirs: s.text, kept };
      }
      s.text = text;
      persist();
      return { result: "ok", seen: stamp(text), words: words(text) };
    },
    shelf_now: async () => ({
      root: place_.root, private: place_.root === "/data/data/grimoire/Books",
      books: 1, shared_storage: true,
      places: [
        { name: "Documents", path: "/storage/emulated/0/Documents", books: 0, vault: false },
        { name: "Vault", path: "/storage/emulated/0/Documents/Vault", books: 0, vault: true },
      ],
    }),
    folders: async ({ dir }) => (demoFolders[dir] ?? []),
    choose_shelf: async ({ dir }) => { place_.root = dir; return 1; },
    ask_for_storage: async () => {},
    resuming: async () => {
      const s = shelf[place_.book]?.scenes.find(x => x.path === place_.scene);
      return !s ? null : {
        book: place_.book, book_title: shelf[place_.book].title, line:place_.line, column:place_.column,
        path: s.path, title: s.title, place: s.place,
        paragraph: place_.line + 1, machine: "bazzite",
        when: place_.when,
      };
    },
    mark_place: async ({ book, scene, line, column }) => {
      place_ = { ...place_, book, scene, line, column, when: new Date().toLocaleString(undefined, { weekday: "long", day: "numeric", month: "long", hour: "numeric", minute: "2-digit" }) };
    },
    simulate({book,path}) {
    const s = shelf[book].scenes.find(s => s.path === path);
    s.text = `${s.text.trimEnd()}\n\nThe desktop added this line while the phone was open.\n`;
    persist();
    },
    drop_copy: async ({ book, path }) => {
      shelf[book].scenes = shelf[book].scenes.filter(s => s.path !== path);
      persist();
    },
  };

  window.grimoireDemo = mock;
})();
