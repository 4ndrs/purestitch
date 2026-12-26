// Drop this file into mpv's scripts directory alongside PureMPV.
var options = { executable: "pstitch", keybinding: "ctrl+j" };
mp.options.read_options(options, "pstitch-helper");

// PureMPV publishes marks without a file identifier. Require inherited
// marks to be cleared or replaced before using them on a new file.
var inherited = {};
function cropString(data) {
  var box = data && data.cropbox;
  if (box && box.w != null && box.h != null) {
    return [box.w, box.h, box.x, box.y].join(":");
  }
}
mp.register_event("end-file", function () {
  var data = mp.get_property_native("user-data/PureMPV");
  var marks = data && data.timestamps;
  inherited.start = marks && marks.start;
  inherited.end = marks && marks.end;
  inherited.crop = cropString(data);
});
mp.observe_property("user-data/PureMPV", "native", function (_, data) {
  var marks = data && data.timestamps;
  if (!marks || marks.start !== inherited.start) inherited.start = null;
  if (!marks || marks.end !== inherited.end) inherited.end = null;
  if (cropString(data) !== inherited.crop) inherited.crop = null;
});

function stitch() {
  var path = mp.get_property("path");
  var data = mp.get_property_native("user-data/PureMPV");
  var marks = data && data.timestamps;
  if (!path || !marks || !marks.start || !marks.end) {
    mp.osd_message("Mark a start and end with PureMPV first", 4);
    return;
  }
  var crop = cropString(data);
  if (
    marks.start === inherited.start ||
    marks.end === inherited.end ||
    (crop && crop === inherited.crop)
  ) {
    mp.osd_message(
      "Clear previous PureMPV marks and crop, then select again",
      5
    );
    return;
  }
  var args = [options.executable];
  if (crop) args.push("--crop", crop);
  args.push("--", path, marks.start, marks.end);

  mp.osd_message("Stitching pan...");
  mp.command_native_async(
    {
      name: "subprocess",
      args: args,
      playback_only: false,
      capture_stdout: true,
      capture_stderr: true
    },
    function (ok, result, error) {
      if (ok && result.status === 0) {
        mp.osd_message("Saved " + result.stdout.trim(), 5);
      } else {
        var reason =
          (result && result.stderr) || error || "Check the executable and PATH";
        mp.osd_message("PureStitch failed: " + reason.trim(), 5);
      }
    }
  );
}

mp.add_key_binding(options.keybinding, "pstitch", stitch);
