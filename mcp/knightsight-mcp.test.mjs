// Runs the MCP server over stdio against a stand-in for the panel on the pipe or port the
// server talks to. `node --test mcp/knightsight-mcp.test.mjs` runs it.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import net from 'node:net';
import readline from 'node:readline';
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const SERVER = fileURLToPath(new URL('./knightsight-mcp.mjs', import.meta.url));
const ENDPOINT = process.platform === 'win32' ? '\\\\.\\pipe\\knightsight' : 47613;

// Answers each request line with what answer returns for it, and keeps the requests.
async function panel(answer) {
  const seen = [];
  const server = net.createServer((socket) => {
    readline.createInterface({ input: socket }).on('line', (line) => {
      const request = JSON.parse(line);
      seen.push(request);
      socket.write(JSON.stringify(answer(request, seen.length)) + '\n');
    });
  });
  await new Promise((resolve) => server.listen(ENDPOINT, resolve));
  return { seen, close: () => new Promise((resolve) => server.close(resolve)) };
}

function client() {
  const child = spawn(process.execPath, [SERVER], { stdio: ['pipe', 'pipe', 'inherit'], env: { ...process.env, KNIGHTSIGHT_SSH: '' } });
  const waiting = new Map();
  const notices = [];
  readline.createInterface({ input: child.stdout }).on('line', (line) => {
    const msg = JSON.parse(line);
    if (msg.id === undefined) notices.push(msg);
    else waiting.get(msg.id)?.(msg);
  });
  let id = 0;
  const call = (method, params) => new Promise((resolve) => {
    waiting.set(++id, resolve);
    child.stdin.write(JSON.stringify({ jsonrpc: '2.0', id, method, params }) + '\n');
  });
  return { call, notices, close: () => child.kill() };
}

const PNG = 'iVBORw0KGgo=';
const ROUND = {
  ok: true, round: 2, sent: '2026-11-15T13:03:12Z', title: 'notes.txt - Notepad', width: 1180, height: 720, image: PNG,
  notes: [
    { number: 3, text: 'The button is cut off.', author: 'Junker', marks: [{ label: '3', x: 120, y: 80, width: 160, height: 40, image: PNG }] },
    {
      number: 4, text: 'Why two scrollbars?', author: 'Junker',
      marks: [{ label: '4a', x: 400, y: 300, pin: true, image: PNG }, { label: '4b', x: 10, y: 20, width: 30, height: 40, image: PNG }],
    },
    {
      number: 5, text: 'Call it Open.', author: '',
      marks: [{
        label: '5', x: 50, y: 30, width: 40, height: 24, image: PNG,
        element: { type: 'menu item', name: 'Edit', path: 'window "notes.txt - Notepad" > menu bar "Application" > menu item "Edit"' },
      }],
    },
    {
      number: 6, text: 'Round this off.', author: 'Junker',
      marks: [{
        label: '6', x: 144, y: 69, width: 72, height: 57, drawing: true, image: PNG,
        strokes: [{ width: 6, points: [[150, 75], [180, 100], [210, 120]] }, { width: 12.5, points: [[180, 90], [195, 105]] }],
      }],
    },
  ],
};

async function session(answer, body) {
  const p = await panel(answer);
  const c = client();
  try {
    await body(c, p.seen);
  } finally {
    c.close();
    await p.close();
  }
}

test('lists the pinboard among the tools with a wait in seconds', async () => {
  await session(() => ({ ok: true }), async (c) => {
    const { result } = await c.call('tools/list', {});
    const pinboard = result.tools.find((t) => t.name === 'pinboard');
    assert.ok(pinboard, 'pinboard is listed');
    assert.equal(pinboard.inputSchema.properties.wait.type, 'number');
  });
});

test('says how notes get sent while none have been', async () => {
  await session(() => ({ ok: true, round: 0 }), async (c, seen) => {
    const { result } = await c.call('tools/call', { name: 'pinboard', arguments: {} });
    assert.equal(result.isError, undefined);
    assert.match(result.content[0].text, /No notes have been sent yet/);
    assert.match(result.content[0].text, /Ctrl\+Shift\+A/);
    assert.deepEqual(seen, [{ cmd: 'notes', confirm: true }]);
  });
});

test('returns each note with the places of its marks, the marked picture and a crop per mark', async () => {
  await session(() => ROUND, async (c) => {
    const { result } = await c.call('tools/call', { name: 'pinboard', arguments: {} });
    const [summary, frame, ...spots] = result.content;
    assert.equal(result.content.length, 12);
    assert.match(summary.text, /^Round 2, sent 2026-11-15T13:03:12Z on "notes.txt - Notepad"/);
    assert.match(summary.text, /1180 x 720/);
    assert.match(summary.text, /^3\. From Junker: The button is cut off\.\n {3}3: 120, 80, 160 x 40$/m);
    assert.match(summary.text, /^4\. From Junker: Why two scrollbars\?\n {3}4a: a pin at 400, 300\n {3}4b: 10, 20, 30 x 40$/m);
    assert.deepEqual(frame, { type: 'image', data: PNG, mimeType: 'image/png' });
    assert.deepEqual(spots.filter((part) => part.type === 'text').map((part) => part.text), ['Spot 3:', 'Spot 4a:', 'Spot 4b:', 'Spot 5:', 'Spot 6:']);
    assert.equal(spots.filter((part) => part.type === 'image').length, 5);
  });
});

test('names the element a mark sits on and the way to it', async () => {
  await session(() => ROUND, async (c) => {
    const { result } = await c.call('tools/call', { name: 'pinboard', arguments: {} });
    assert.match(result.content[0].text, /^5\. Call it Open\.\n {3}5: 50, 30, 40 x 24, on window "notes\.txt - Notepad" > menu bar "Application" > menu item "Edit"$/m);
  });
});

test('gives a drawing with its box and every stroke with its width', async () => {
  await session(() => ROUND, async (c) => {
    const { result } = await c.call('tools/call', { name: 'pinboard', arguments: {} });
    assert.match(result.content[0].text, /^6\. From Junker: Round this off\.\n {3}6: a drawing at 144, 69, 72 x 57, 2 strokes\n {6}stroke 1, 6 px: 150,75 180,100 210,120\n {6}stroke 2, 12\.5 px: 180,90 195,105$/m);
  });
});

test('shows every picture the notes were pinned on and which note sits on which', async () => {
  const screens = {
    ...ROUND,
    pictures: [{ image: PNG, width: 1180, height: 720, notes: [3, 4] }, { image: PNG, width: 1180, height: 700, notes: [5, 6] }],
    notes: ROUND.notes.map((note, i) => ({ ...note, picture: i < 2 ? 1 : 2 })),
  };
  await session(() => screens, async (c) => {
    const { result } = await c.call('tools/call', { name: 'pinboard', arguments: {} });
    const texts = result.content.filter((part) => part.type === 'text').map((part) => part.text);
    assert.match(texts[0], /pinned on 2 pictures/);
    assert.match(texts[0], /^3\. From Junker: The button is cut off\. \(picture 1\)$/m);
    assert.match(texts[0], /^5\. Call it Open\. \(picture 2\)$/m);
    assert.ok(texts.includes('Picture 1, 1180 x 720, notes 3, 4:'), texts.join('\n'));
    assert.ok(texts.includes('Picture 2, 1180 x 700, notes 5, 6:'), texts.join('\n'));
    assert.equal(result.content.filter((part) => part.type === 'image').length, 7);
  });
});

test('leaves out the kind an older KnightSight still sends', async () => {
  const older = { ...ROUND, notes: [{ ...ROUND.notes[0], kind: 'bug' }] };
  await session(() => older, async (c) => {
    const { result } = await c.call('tools/call', { name: 'pinboard', arguments: {} });
    assert.match(result.content[0].text, /^3\. From Junker: The button is cut off\.$/m);
    assert.doesNotMatch(result.content[0].text, /Bug/);
  });
});

test('puts an approval at the top, also without notes', async () => {
  const approved = { ok: true, round: 3, sent: '2026-11-18T09:00:00Z', title: 'Preview', width: 800, height: 600, image: PNG, approved: true, notes: [] };
  await session(() => approved, async (c) => {
    const { result } = await c.call('tools/call', { name: 'pinboard', arguments: {} });
    assert.match(result.content[0].text, /^Approved: everything fits\. The person looked at the preview and signed it off\.\nRound 3/);
    assert.equal(result.content.length, 2);
  });
  await session(() => ({ ...ROUND, approved: true }), async (c) => {
    const { result } = await c.call('tools/call', { name: 'pinboard', arguments: {} });
    assert.match(result.content[0].text, /^Approved: everything fits\. The person looked at the preview and signed it off, with the notes below\./);
    assert.match(result.content[0].text, /^3\. From Junker/m);
  });
});

test('waits for a round not read yet', async () => {
  const answer = (request, n) => (n < 3 || request.read ? { ok: true, round: 1 } : ROUND);
  await session(answer, async (c, seen) => {
    const { result } = await c.call('tools/call', { name: 'pinboard', arguments: { wait: 30 }, _meta: { progressToken: 'p' } });
    assert.match(result.content[0].text, /^Round 2/);
    assert.deepEqual(seen.slice(0, 3), Array(3).fill({ cmd: 'notes', unread: true, confirm: true }));
    assert.ok(c.notices.some((n) => n.method === 'notifications/progress' && n.params.progressToken === 'p'));
  });
});

// Stands in for a panel that keeps rounds until they are confirmed, oldest first.
function keeper(rounds) {
  const waiting = [...rounds];
  return (request) => {
    if (request.read !== undefined) {
      while (waiting.length && waiting[0].round <= request.read) waiting.shift();
      return { ok: true };
    }
    return waiting[0] ?? { ok: true, round: rounds.at(-1).round };
  };
}

test('confirms a round once it has it, so the panel lets it go', async () => {
  await session(keeper([ROUND]), async (c, seen) => {
    await c.call('tools/call', { name: 'pinboard', arguments: { wait: 30 } });
    assert.deepEqual(seen, [
      { cmd: 'notes', unread: true, confirm: true },
      { cmd: 'notes', read: 2 },
      { cmd: 'notes', unread: true, confirm: true },
    ]);
  });
});

test('brings every round that waited, the oldest first', async () => {
  const later = { ...ROUND, round: 3, sent: '2026-11-15T13:09:40Z', notes: [ROUND.notes[0]] };
  await session(keeper([ROUND, later]), async (c) => {
    const { result } = await c.call('tools/call', { name: 'pinboard', arguments: {} });
    const heads = result.content.filter((part) => part.type === 'text' && part.text.startsWith('Round'));
    assert.deepEqual(heads.map((part) => part.text.match(/^Round \d+/)[0]), ['Round 2', 'Round 3']);
  });
});

test('gives up waiting after the time it was given', async () => {
  await session(() => ({ ok: true, round: 1 }), async (c) => {
    const started = Date.now();
    const { result } = await c.call('tools/call', { name: 'pinboard', arguments: { wait: 1 } });
    assert.ok(Date.now() - started < 4000);
    assert.equal(result.isError, undefined);
    assert.match(result.content[0].text, /No new notes within 1 second\./);
  });
});

test('passes a refusal from the panel on as an error', async () => {
  await session(() => ({ ok: false, error: 'Something broke.' }), async (c) => {
    const { result } = await c.call('tools/call', { name: 'pinboard', arguments: { wait: 30 } });
    assert.equal(result.isError, true);
    assert.equal(result.content[0].text, 'Something broke.');
  });
});

test('tells that notes wait for KnightSight to run again', async () => {
  const c = client();
  try {
    const { result } = await c.call('tools/call', { name: 'pinboard', arguments: { wait: 30 } });
    assert.equal(result.isError, true);
    assert.match(result.content[0].text, /KnightSight is not running/);
    assert.match(result.content[0].text, /kept/);
  } finally {
    c.close();
  }
});

const SHOT = {
  ok: true, title: 'Quest Log', width: 600, height: 400, image: PNG,
  elements: [
    { ref: 'e1', role: 'edit', name: 'New quest', x: 20, y: 40, width: 400, height: 30 },
    { ref: 'e2', role: 'button', name: 'Add', x: 430, y: 40, width: 60, height: 30 },
  ],
};

test('lists the controls of a look with their refs', async () => {
  await session(() => SHOT, async (c) => {
    const { result } = await c.call('tools/call', { name: 'look', arguments: {} });
    assert.match(result.content[0].text, /^Controls:$/m);
    assert.match(result.content[0].text, /^e2 button "Add" at 430, 40, 60 x 30$/m);
    assert.equal(result.content[1].type, 'image');
  });
});

test('offers a click that comes from the foreground, also as a step', async () => {
  await session(() => ({ ok: true }), async (c) => {
    const list = (await c.call('tools/list', {})).result.tools;
    const click = list.find((t) => t.name === 'click');
    const steps = list.find((t) => t.name === 'steps');
    assert.equal(click.inputSchema.properties.foreground.type, 'boolean');
    assert.equal(steps.inputSchema.properties.steps.items.properties.foreground.type, 'boolean');
  });
});

test('names every tool, describes every argument and marks the tools that only read', async () => {
  await session(() => ({ ok: true }), async (c) => {
    const { tools } = (await c.call('tools/list', {})).result;
    for (const { name, title, inputSchema } of tools) {
      assert.ok(title, `${name} has a title`);
      const { properties } = inputSchema;
      const nested = properties.steps?.items.properties ?? {};
      for (const [field, schema] of Object.entries({ ...nested, ...properties })) assert.ok(schema.description, `${name}.${field} has a description`);
    }
    assert.deepEqual(tools.filter((t) => t.annotations?.readOnlyHint).map((t) => t.name), ['look', 'wait']);
  });
});

test('tells the agent on connecting where to begin', async () => {
  await session(() => ({ ok: true }), async (c) => {
    assert.match((await c.call('initialize', {})).result.instructions, /^Call look first\./);
  });
});

test('offers a start with a program and its args or a url', async () => {
  await session(() => ({ ok: true }), async (c) => {
    const start = (await c.call('tools/list', {})).result.tools.find((t) => t.name === 'start');
    const { program, args, url, look } = start.inputSchema.properties;
    assert.deepEqual([program.type, args.items.type, url.type, look.type], ['string', 'string', 'string', 'boolean']);
  });
});

test('starts a program on the own desk and looks at it', async () => {
  const answer = (r) => (r.cmd === 'look'
    ? { ok: true, title: 'Own desk', width: 1280, height: 800, image: PNG }
    : { ok: true, message: 'Started notepad.exe.' });
  await session(answer, async (c, seen) => {
    const { result } = await c.call('tools/call', { name: 'start', arguments: { program: 'notepad.exe', args: ['a.txt'], look: true, wait: 0 } });
    assert.match(result.content[0].text, /^Started notepad\.exe\./);
    assert.equal(result.content[1].type, 'image');
    assert.deepEqual(seen, [{ program: 'notepad.exe', args: ['a.txt'], cmd: 'start' }, { cmd: 'look' }]);
  });
});

test('clicks an element by its ref', async () => {
  await session(() => ({ ok: true, message: 'Clicked.' }), async (c, seen) => {
    const { result } = await c.call('tools/call', { name: 'click', arguments: { ref: 'e2' } });
    assert.equal(result.content[0].text, 'Clicked.');
    assert.deepEqual(seen, [{ ref: 'e2', cmd: 'click' }]);
  });
});

test('says whether a refused action may have reached the window', async () => {
  await session(() => ({ ok: false, error: 'The point lies outside the share.' }), async (c) => {
    const { result } = await c.call('tools/call', { name: 'click', arguments: { x: 900, y: 10 } });
    assert.equal(result.isError, true);
    assert.match(result.content[0].text, /safe to try again/);
  });
  await session(() => ({ ok: false, error: 'The window stopped answering.', delivered: 'maybe' }), async (c) => {
    const { result } = await c.call('tools/call', { name: 'type', arguments: { text: 'hi' } });
    assert.match(result.content[0].text, /may have arrived\. Look before trying again\./);
  });
});

test('waits until a control with the text shows up', async () => {
  const answer = (request, n) => (n < 3 ? { ...SHOT, elements: [] } : SHOT);
  await session(answer, async (c, seen) => {
    const { result } = await c.call('tools/call', { name: 'wait', arguments: { text: 'add' } });
    assert.match(result.content[0].text, /^Found e2 button "Add"/);
    assert.equal(seen.length, 3);
    assert.ok(seen.every((r) => r.cmd === 'look'));
  });
});

test('gives up waiting for a control after the seconds it was given', async () => {
  await session(() => ({ ...SHOT, elements: [] }), async (c) => {
    const started = Date.now();
    const { result } = await c.call('tools/call', { name: 'wait', arguments: { text: 'Delete', seconds: 1 } });
    assert.ok(Date.now() - started < 4000);
    assert.equal(result.isError, true);
    assert.match(result.content[0].text, /within 1 second\./);
  });
});

// A stand-in for ssh on the PATH. As a tunnel it takes requests and closes without an answer,
// the way nothing listening on the desk shows up. Asked a command, it answers like a desk
// where desk says whether it is Windows or not and whether KnightSight runs.
const FAKE_SSH = `#!/usr/bin/env node
const net = require('node:net');
const args = process.argv.slice(2);
if (args.includes('-N')) {
  const local = Number(args[args.indexOf('-L') + 1].split(':')[1]);
  net.createServer((socket) => { socket.on('error', () => {}); socket.once('data', () => socket.end()); }).listen(local, '127.0.0.1');
} else {
  const [system, runs] = process.env.FAKE_DESK.split(' ');
  const command = args.at(-1);
  if (command.startsWith('tasklist')) {
    if (system !== 'windows') process.exit(127);
    console.log(runs === 'runs' ? 'KnightSight.exe  4242 Console  1  55.240 K' : 'INFO: No tasks are running which match the specified criteria.');
  } else process.exit(runs === 'runs' ? 0 : 1);
}
`;

async function deskCall(desk) {
  const { mkdtemp, writeFile, chmod, rm } = await import('node:fs/promises');
  const { tmpdir } = await import('node:os');
  const { join, delimiter } = await import('node:path');
  const bin = await mkdtemp(join(tmpdir(), 'knightsight-ssh-'));
  await writeFile(join(bin, 'ssh'), FAKE_SSH);
  await chmod(join(bin, 'ssh'), 0o755);
  const child = spawn(process.execPath, [SERVER], {
    stdio: ['pipe', 'pipe', 'inherit'],
    env: { ...process.env, KNIGHTSIGHT_SSH: 'desk', FAKE_DESK: desk, PATH: bin + delimiter + process.env.PATH },
  });
  try {
    const line = await new Promise((resolve) => {
      readline.createInterface({ input: child.stdout }).once('line', resolve);
      child.stdin.write(JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name: 'pinboard', arguments: {} } }) + '\n');
    });
    return JSON.parse(line).result;
  } finally {
    child.kill();
    await rm(bin, { recursive: true, force: true });
  }
}

const onUnix = { skip: process.platform === 'win32' && 'the stand-in for ssh is a script' };

test('tells a KnightSight that runs but does not answer from one that is not running', onUnix, async () => {
  for (const system of ['windows', 'unix']) {
    const silent = await deskCall(`${system} runs`);
    assert.equal(silent.isError, true);
    assert.match(silent.content[0].text, /^KnightSight runs on desk, but nothing answers on its port 47613\./);
    const gone = await deskCall(`${system} stopped`);
    assert.match(gone.content[0].text, /^KnightSight is not running\. .* It was looked for on desk\./);
    assert.match(gone.content[0].text, /kept/);
  }
});
