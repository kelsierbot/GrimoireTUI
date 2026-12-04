const { test } = require('node:test');
const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const { join } = require('node:path');
const { runInNewContext } = require('node:vm');

test('M38 Tab traverses page controls and outline keys stay on tabs', () => {
  const source=readFileSync(join(__dirname,'src/pages/index.astro'),'utf8');
  const script=source.split('<script is:inline define:vars={{ REPO }}>')[1].split('</script>')[0];
  const handlers={};
  function node() {
    return {
      dataset: {}, classList: { toggle() {} }, setAttribute() {},
      addEventListener(event, handler) { this[event] = handler; },
      focus() {},
    };
  }
  const tabs=[node(),node()]; tabs[0].dataset.id='what'; tabs[1].dataset.id='why';
  const ids=new Map();
  const doc={getElementById(id){if(!ids.has(id))ids.set(id,node());return ids.get(id);},
    querySelectorAll(q){return q==='[role="tab"]'?tabs:[];},addEventListener(key,fn){handlers[key]=fn;}};
  runInNewContext(script,{document:doc,location:{hash:''},history:{replaceState(){}},addEventListener:(key,fn)=>handlers[key]=fn});
  function key(name,target,shiftKey=false){let cancelled=false;handlers.keydown({key:name,shiftKey,target,preventDefault(){cancelled=true;}}); return cancelled;}
  const link={tagName:'A',closest(){return null;}};
  assert.equal(key('Tab',link),false); assert.equal(key('Tab',link,true),false);
  assert.equal(key('j',link),false); assert.equal(key('ArrowDown',tabs[0]),true);
  assert.equal(tabs[1].tabIndex,0);
  ids.get('tree').focusin();
  assert.equal(ids.get('tree').dataset.focused,'true');
  ids.get('doc').focusin();
  assert.equal(ids.get('tree').dataset.focused,'false');
  assert.equal(ids.get('doc').dataset.focused,'true');
});
