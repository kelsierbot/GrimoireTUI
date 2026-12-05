const { test } = require('node:test');
const assert = require('node:assert/strict');
const vm = require('node:vm');
const fs = require('node:fs');
const path = require('node:path');
const html = fs.readFileSync(path.join(__dirname, 'src/index.html'), 'utf8');
const script = html.split('<script>')[1].split('</script>')[0];

function desk() {
  const nodes = new Map();
  const storage = new Map();
  const files = new Map([['a', 'first'], ['b', 'second']]);
  const ui = id => {
    if (!nodes.has(id)) nodes.set(id, {
      focus() {}, setSelectionRange(a,b) { this.selectionStart=a; this.selectionEnd=b; },
      dataset: {}, children: [], hidden: true,
      addEventListener(event, fn) { this[event] = fn; },
      append(node) { this.children.push(node); },
    });
    return nodes.get(id);
  };
  const seen = text => ({ hash: text, len: text.length, existed: true });
  const native = { fail: false, async invoke(name, args) {
    if (name === 'mark_place') native.place=args;
    if (name === 'resuming') return native.resume;
    if (name === 'books') return [{path:'book', title:'Novel', words:2, scenes:2}];
    if (name === 'shelf_now') return { root:'/books', private:true };
    if (name === 'outline') return {title:'Novel', words:2, scenes:[]};
    if (name === 'read_scene') {
      assert.equal(args.book,'book','read belongs to the selected book');
      const text = files.get(args.path);
      return {text, seen:seen(text), path:args.path, title:args.path};
    }
    if (name === 'save_scene') {
      assert.equal(args.book,'book','write belongs to the selected book');
      if (native.fail) throw Error('disk full');
      const old = files.get(args.path);
      if (args.seen.hash !== old) return {result:'conflict', theirs:old, kept:'parked'};
      files.set(args.path,args.text);
      return {result:'ok', seen:seen(args.text), words:1};
    }
    return null;
  }};
  const context = {
    window:{ __TAURI__:{core:native} }, document:{
      getElementById:ui, createElement:()=>ui(Symbol()), querySelector:ui,
      querySelectorAll:()=>[ui('first')], addEventListener(){}, visibilityState:'visible',
    },
    localStorage:{ getItem:k=>storage.get(k), setItem:(k,v)=>storage.set(k,v), removeItem:k=>storage.delete(k) },
    setTimeout:()=>1, clearTimeout(){}, console,
  };
  vm.runInNewContext(script.replace('  showShelf();\n})();', '  globalThis.api = {showEditor, save, showShelf};\n})();'),context);
  return {ui, files, native, storage, open:id=>context.api.showEditor({path:id, book:'book'}), shelf:()=>context.api.showShelf(), save:()=>context.api.save(),
    type(text) { ui('scene-text').value=text; ui('scene-text').input(); }};
}

test('C02 switching scenes flushes the draft to its own scene',async()=>{
  const d=desk(); await d.open('a'); d.type('my edit'); await d.open('b'); await d.save();
  assert.equal(d.files.get('a'),'my edit');
  assert.equal(d.files.get('b'),'second');
});

test('M03 Keep mine requires a new choice after another desktop edit',async()=>{
  const d=desk(); await d.open('a'); d.files.set('a','desktop'); d.type('my edit'); await d.save();
  d.files.set('a','newer desktop'); await d.ui('keep-mine').click();
  assert.equal(d.files.get('a'),'newer desktop');
  assert.equal(d.ui('theirs-text').textContent,'newer desktop');
});

test('M29 disk failure retains a retryable draft and displays the error',async()=>{
  const d=desk(); await d.open('a'); d.native.fail=true; d.type('my draft');
  await d.save().catch(()=>{});
  assert.match(d.ui('saved-state').textContent,/disk full/i);
  assert.ok([...d.storage.values()].some(text=>text.includes('my draft')));
  d.native.fail=false; await d.save(); assert.equal(d.files.get('a'),'my draft');
});


test('M28 tag-like scene titles remain literal text in the title bar',async()=>{
  const d=desk(); d.files.set('<old title>','draft'); await d.open('<old title>');
  assert.equal(d.ui('bar-title').textContent,'<old title>');
});
test('M37 New book stays available on an occupied shelf',()=>{
  const empty=html.split('<div id="empty-shelf"')[1].split('</div>')[0];
  assert.ok(!empty.includes('id="new-book-form"'));
  assert.ok(html.includes('id="new-book-form"'));
});

test('resume restores a clamped Unicode column and remembers reading without an edit',async()=>{
  const d=desk(); d.files.set('a','one\n😀two');
  d.native.resume={book:'book',path:'a',line:41,column:2,paragraph:42};
  await d.shelf(); await d.ui('resume').click();
  assert.equal(d.ui('scene-text').selectionStart,7);
  d.ui('scene-text').selectionStart=6; await d.ui('back').onclick();
  assert.equal(d.native.place.line,1); assert.equal(d.native.place.column,1);
});

test('the browser prototype opens each book and reads its own manuscript',async()=>{
  const context={window:{},localStorage:{getItem:()=>null,setItem(){}}};
  vm.runInNewContext(fs.readFileSync(path.join(__dirname,'src/demo.js'),'utf8'),context);
  const backend=context.window.grimoireDemo;
  const [first,second]=await backend.books();
  const outline=await backend.outline({book:second.path});
  assert.equal(outline.title,second.title);
  const row=outline.scenes[0];
  assert.equal((await backend.read_scene({book:second.path,path:row.path})).title,'The Ledger');
  assert.ok(!(await backend.outline({book:first.path})).scenes.some(s=>s.path===row.path));
  assert.ok(fs.readFileSync(path.join(__dirname,'prototype.html'),'utf8').includes('url=src/index.html'));
});
