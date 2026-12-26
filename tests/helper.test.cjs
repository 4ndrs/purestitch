const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");

function setup() {
  const data = {
    timestamps: { start: "00:00:00.500", end: "00:00:02.500" },
    cropbox: { w: 400, h: 240, x: 20, y: 10 },
  };
  const calls = [],
    messages = [],
    events = {};
  let invoke, observe;
  const mp = {
    options: {
      read_options(opts, name) {
        assert.equal(name, "pstitch-helper");
        opts.executable = "/a path/pstitch";
      },
    },
    get_property(name) {
      assert.equal(name, "path");
      return 'a "file".mkv';
    },
    get_property_native(name) {
      assert.equal(name, "user-data/PureMPV");
      return data;
    },
    add_key_binding(key, name, fn) {
      assert.equal(key, "ctrl+j");
      assert.equal(name, "pstitch");
      invoke = fn;
    },
    command_native_async(cmd, done) {
      calls.push({ cmd, done });
    },
    osd_message(text) {
      messages.push(text);
    },
    register_event(name, fn) {
      events[name] = fn;
    },
    observe_property(name, type, fn) {
      observe = fn;
    },
  };
  vm.runInNewContext(fs.readFileSync("pstitch-helper.js", "utf8"), { mp });
  return {
    data,
    calls,
    messages,
    invoke,
    events,
    update: () => observe("user-data/PureMPV", data),
  };
}

test("forwards the range and crop without shell parsing and reports completion", () => {
  const { calls, messages, invoke } = setup();
  invoke();
  assert.equal(calls[0].cmd.name, "subprocess");
  assert.deepEqual(
    [...calls[0].cmd.args],
    [
      "/a path/pstitch",
      "--crop",
      "400:240:20:10",
      "--",
      'a "file".mkv',
      "00:00:00.500",
      "00:00:02.500",
    ],
  );
  calls[0].done(true, { status: 0, stdout: "out.png\n" });
  assert.match(messages.at(-1), /out.png/);
});

test("requires both marks and rejects marks carried over from a previous file", () => {
  const { calls, messages, invoke, data, events, update } = setup();
  events["end-file"]();
  invoke();
  assert.equal(calls.length, 0);
  data.timestamps.end = null;
  update();
  invoke();
  assert.equal(calls.length, 0);
  assert.match(messages.at(-1), /PureMPV/);
  data.timestamps.start = null;
  update();
  data.timestamps = { start: "00:00:00.500", end: "00:00:02.500" };
  data.cropbox = {};
  update();
  invoke();
  assert.deepEqual(
    [...calls[0].cmd.args],
    ["/a path/pstitch", "--", 'a "file".mkv', "00:00:00.500", "00:00:02.500"],
  );
  calls[0].done(true, { status: 1, stderr: "bad crop" });
  assert.match(messages.at(-1), /bad crop/);
});
