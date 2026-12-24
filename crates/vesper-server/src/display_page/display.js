/*
 * Vesper's browser screen (spec "browser screens", 2026-11-13), served by the hub at /display.
 *
 * Any screen with a browser becomes a screen: it makes a key, enrols with this screen's size,
 * shows the hub's claim card (the code and a QR), then the hub's pictures once a second, asking
 * with the last ETag so an unchanged picture costs nothing. A heartbeat every 30 s says what it
 * measured about itself. If the hub cannot be reached the last picture stays up with an OFFLINE
 * mark; if the hub forgets the screen (401), it starts over with a new key.
 *
 * ES5 on purpose, for TV browsers as old as Chromium 38: no let, const, arrow functions,
 * classes, template strings, modules or Promises of its own; XMLHttpRequest, not the newer
 * request API. Every newer API (Wake Lock, full screen, requestAnimationFrame, blob URLs) is
 * feature-tested before use. web/src/lib/display-page.test.ts parses this file as ES5 and checks
 * the guards.
 */
(function () {
  "use strict";

  var win = window;
  var doc = document;
  var nav = win.navigator || {};
  var VERSION = String(win.VESPER_VERSION || "dev");
  var KEY_NAME = "vesper-screen-key";
  var ASKED_NAME = "vesper-screen-fullscreen";
  var HOME_NAME = "vesper-screen-home-screen";
  var RELOADED_NAME = "vesper-screen-reloaded";

  var FRAME_MS = 1000;
  var RETRY_MS = 3000;
  var PENDING_STATE_MS = 5000;
  var BEAT_MS = 30000;
  var SETTLE_MS = 1000;
  var IDLE_MS = 3000;
  var HEALTH_MS = 600000;
  var TIMEOUT_MS = 20000;

  function $(id) {
    return doc.getElementById(id);
  }
  function now() {
    return new Date().getTime();
  }
  function later(fn, ms) {
    return win.setTimeout(fn, ms);
  }
  function display(el, how) {
    if (el) el.style.display = how;
  }
  function on(target, name, fn) {
    if (target && target.addEventListener) target.addEventListener(name, fn, false);
  }
  function parse(text) {
    try {
      return JSON.parse(text);
    } catch (e) {
      return null;
    }
  }

  /* ---- the key: localStorage, a cookie when localStorage throws ---- */

  function cookieGet(name) {
    var parts = (doc.cookie || "").split(";");
    for (var i = 0; i < parts.length; i++) {
      var kv = parts[i].replace(/^\s+/, "");
      if (kv.indexOf(name + "=") === 0) return decodeURIComponent(kv.substring(name.length + 1));
    }
    return null;
  }
  function cookieSet(name, value, days) {
    var when = new Date(now() + days * 86400000).toUTCString();
    doc.cookie = name + "=" + encodeURIComponent(value) + "; expires=" + when + "; path=/display; SameSite=Strict";
  }
  function read(name) {
    var v = null;
    try {
      v = win.localStorage.getItem(name);
    } catch (e) {
      v = null;
    }
    return v === null ? cookieGet(name) : v;
  }
  /** The name before 0.7: a browser claimed then keeps its key, and so its place on the hub. */
  function oldName(name) {
    return name.replace("vesper-screen-", "vesper-wall-");
  }
  var store = {
    get: function (name) {
      var v = read(name);
      return v === null ? read(oldName(name)) : v;
    },
    set: function (name, value) {
      try {
        win.localStorage.setItem(name, value);
        return;
      } catch (e) {
        cookieSet(name, value, 3650);
      }
    },
    remove: function (name) {
      try {
        win.localStorage.removeItem(name);
        win.localStorage.removeItem(oldName(name));
      } catch (e) {
        /* the cookies below */
      }
      cookieSet(name, "", -1);
      cookieSet(oldName(name), "", -1);
    }
  };

  function randomBytes(n) {
    var out = [];
    var c = win.crypto || win.msCrypto;
    var i;
    if (c && c.getRandomValues && win.Uint8Array) {
      var a = new win.Uint8Array(n);
      c.getRandomValues(a);
      for (i = 0; i < n; i++) out.push(a[i]);
      return out;
    }
    for (i = 0; i < n; i++) out.push(Math.floor(Math.random() * 256));
    return out;
  }
  function newKey() {
    var b = randomBytes(32);
    var s = "";
    for (var i = 0; i < b.length; i++) s += String.fromCharCode(b[i]);
    return win.btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
  }
  function loadKey() {
    var k = store.get(KEY_NAME);
    if (!k || !/^[A-Za-z0-9_-]{43}$/.test(k)) k = newKey();
    store.set(KEY_NAME, k);
    return k;
  }

  /* ---- requests ---- */

  /** done(status, xhr): status 0 when the hub could not be reached or took too long. */
  function request(method, url, opts, done) {
    var x = new XMLHttpRequest();
    var finished = false;
    x.open(method, url, true);
    if (opts.key) x.setRequestHeader("Authorization", "Bearer " + opts.key);
    if (opts.etag) x.setRequestHeader("If-None-Match", opts.etag);
    if (opts.body !== undefined) x.setRequestHeader("Content-Type", "application/json");
    if (opts.binary) binaryResponse(x);
    var timer = later(function () {
      if (finished) return;
      finished = true;
      try {
        x.abort();
      } catch (e) {
        /* already gone */
      }
      done(0, x);
    }, TIMEOUT_MS);
    x.onreadystatechange = function () {
      if (x.readyState !== 4 || finished) return;
      finished = true;
      win.clearTimeout(timer);
      done(x.status, x);
    };
    try {
      x.send(opts.body === undefined ? null : JSON.stringify(opts.body));
    } catch (e) {
      if (!finished) {
        finished = true;
        win.clearTimeout(timer);
        done(0, x);
      }
    }
  }

  var URLS = win.URL || win.webkitURL;
  var canBlobUrl = !!(URLS && URLS.createObjectURL && URLS.revokeObjectURL && win.Blob);

  /** Ask for the picture as a blob, else bytes, else bytes in a string (very old WebKit). */
  function binaryResponse(x) {
    if (canBlobUrl) {
      try {
        x.responseType = "blob";
      } catch (e) {
        /* not supported: the next */
      }
      if (x.responseType === "blob") return;
    }
    if (win.ArrayBuffer && win.Uint8Array) {
      try {
        x.responseType = "arraybuffer";
      } catch (e) {
        /* not supported: the next */
      }
      if (x.responseType === "arraybuffer") return;
    }
    if (x.overrideMimeType) x.overrideMimeType("text/plain; charset=x-user-defined");
  }

  function base64OfBytes(get, n) {
    var s = "";
    var chunk = [];
    for (var i = 0; i < n; i++) {
      chunk.push(get(i));
      if (chunk.length === 8192) {
        s += String.fromCharCode.apply(null, chunk);
        chunk = [];
      }
    }
    if (chunk.length) s += String.fromCharCode.apply(null, chunk);
    return win.btoa(s);
  }

  /** The picture in a response as a URL an image can load: {url, blob}. */
  function pictureOf(x) {
    var type = (x.getResponseHeader("Content-Type") || "image/png").split(";")[0];
    if (x.responseType === "blob" && x.response) return { url: URLS.createObjectURL(x.response), blob: true };
    if (x.responseType === "arraybuffer" && x.response) {
      var bytes = new win.Uint8Array(x.response);
      var b64 = base64OfBytes(function (i) {
        return bytes[i];
      }, bytes.length);
      return { url: "data:" + type + ";base64," + b64, blob: false };
    }
    var t = x.responseText || "";
    if (!t) return null;
    var text = base64OfBytes(function (i) {
      return t.charCodeAt(i) & 255;
    }, t.length);
    return { url: "data:" + type + ";base64," + text, blob: false };
  }

  /* ---- what this browser is (spec: plain words in the panel) ---- */

  var UA = String(nav.userAgent || "");

  function match(re) {
    var m = UA.match(re);
    return m ? m[1] : "";
  }
  function browserName() {
    var rules = [
      ["Edge", /Edg(?:e|A|iOS)?\/([\d.]+)/],
      ["Samsung Internet", /SamsungBrowser\/([\d.]+)/],
      ["Opera", /(?:OPR|Opera)\/([\d.]+)/],
      ["Firefox", /(?:Firefox|FxiOS)\/([\d.]+)/],
      ["Chrome", /(?:Chrome|CriOS|Chromium)\/([\d.]+)/],
      ["Safari", /Version\/([\d.]+).*Safari/]
    ];
    for (var i = 0; i < rules.length; i++) {
      var v = match(rules[i][1]);
      if (v) return { name: rules[i][0], version: v };
    }
    if (/AppleWebKit/.test(UA)) return { name: "A WebKit browser", version: match(/AppleWebKit\/([\d.]+)/) };
    return { name: "A browser", version: "" };
  }
  function osName() {
    var touchMac = /Macintosh/.test(UA) && (nav.maxTouchPoints || 0) > 1;
    if (/Web0S|webOS/.test(UA)) return "webOS TV";
    if (/Tizen/.test(UA)) return "Tizen";
    if (/AFT[A-Z]|Fire TV/.test(UA)) return "Fire TV";
    if (/Android/.test(UA) && /TV|BRAVIA|GoogleTV|AndroidTV/.test(UA)) return "Android TV";
    if (/Android/.test(UA)) {
      var a = match(/Android ([\d.]+)/);
      return a ? "Android " + a.split(".")[0] : "Android";
    }
    if (/iPad/.test(UA) || touchMac) {
      var p = match(/OS (\d+)_\d+/);
      return p ? "iPadOS " + p : "iPadOS";
    }
    if (/iPhone|iPod/.test(UA)) {
      var o = match(/OS (\d+)_\d+/);
      return o ? "iOS " + o : "iOS";
    }
    if (/CrOS/.test(UA)) return "ChromeOS";
    if (/Windows/.test(UA)) return "Windows";
    if (/Mac OS X|Macintosh/.test(UA)) return "macOS";
    if (/Linux/.test(UA)) return "Linux";
    return "";
  }

  /* ---- the screen ---- */

  function ratio() {
    var r = win.devicePixelRatio;
    return typeof r === "number" && r > 0 ? r : 1;
  }
  function windowSize() {
    var w = win.innerWidth || doc.documentElement.clientWidth || 0;
    var h = win.innerHeight || doc.documentElement.clientHeight || 0;
    return { width: Math.round(w), height: Math.round(h) };
  }
  /** The window in device pixels, within what the hub takes (64 to 3840 each way). */
  function devicePixels() {
    var s = windowSize();
    var w = Math.max(1, s.width * ratio());
    var h = Math.max(1, s.height * ratio());
    var k = Math.min(1, 3840 / w, 3840 / h);
    return {
      width: Math.max(64, Math.min(3840, Math.round(w * k))),
      height: Math.max(64, Math.min(3840, Math.round(h * k)))
    };
  }
  function standalone() {
    if (nav.standalone === true) return true;
    if (win.matchMedia) {
      try {
        return win.matchMedia("(display-mode: standalone)").matches || win.matchMedia("(display-mode: fullscreen)").matches;
      } catch (e) {
        return false;
      }
    }
    return false;
  }

  /* ---- full screen, with every prefix ---- */

  var root = doc.documentElement;
  var requestFs =
    root.requestFullscreen ||
    root.webkitRequestFullscreen ||
    root.webkitRequestFullScreen ||
    root.mozRequestFullScreen ||
    root.msRequestFullscreen;
  var canFullscreen = !!requestFs && doc.fullscreenEnabled !== false && doc.webkitFullscreenEnabled !== false;

  function fullscreenElement() {
    return (
      doc.fullscreenElement ||
      doc.webkitFullscreenElement ||
      doc.webkitCurrentFullScreenElement ||
      doc.mozFullScreenElement ||
      doc.msFullscreenElement ||
      null
    );
  }
  /** Full screen by the API, or a window that already fills the screen (a TV browser, F11). */
  function isFullscreen() {
    if (fullscreenElement()) return true;
    var s = windowSize();
    var sw = (win.screen && win.screen.width) || 0;
    var sh = (win.screen && win.screen.height) || 0;
    return sw > 0 && sh > 0 && s.width >= sw - 1 && s.height >= sh - 1;
  }
  function goFullscreen() {
    if (!requestFs) return;
    try {
      var r = requestFs.call(root);
      if (r && r.then) r.then(null, function () {
        showControls();
      });
    } catch (e) {
      showControls();
    }
  }

  /* ---- never sleep: Screen Wake Lock, else a muted looping video ---- */

  var wakeMethod = "none";
  var sentinel = null;
  var video = null;
  var waking = false;

  function startVideo() {
    if (!video) {
      video = doc.createElement("video");
      video.id = "keep";
      video.muted = true;
      video.loop = true;
      video.setAttribute("muted", "");
      video.setAttribute("loop", "");
      video.setAttribute("playsinline", "");
      video.setAttribute("webkit-playsinline", "");
      video.setAttribute("aria-hidden", "true");
      var kinds = [
        ["/display/keep-awake.mp4", "video/mp4"],
        ["/display/keep-awake.webm", "video/webm"]
      ];
      for (var i = 0; i < kinds.length; i++) {
        var src = doc.createElement("source");
        src.src = kinds[i][0];
        src.type = kinds[i][1];
        video.appendChild(src);
      }
      on(video, "playing", function () {
        if (wakeMethod !== "wake-lock") wakeMethod = "video";
      });
      on(video, "pause", function () {
        if (wakeMethod === "video") wakeMethod = "none";
      });
      on(video, "ended", function () {
        try {
          video.currentTime = 0;
          video.play();
        } catch (e) {
          /* the next tap starts it */
        }
      });
      doc.body.appendChild(video);
    }
    var r;
    try {
      r = video.play();
    } catch (e) {
      r = null;
    }
    if (r && r.then) r.then(null, function () {
      if (wakeMethod === "video") wakeMethod = "none";
    });
  }
  function stopVideo() {
    if (video && !video.paused) {
      try {
        video.pause();
      } catch (e) {
        /* it stops with the page */
      }
    }
  }
  function startWake() {
    if (waking) return;
    if (wakeMethod === "wake-lock" && sentinel && !sentinel.released) return;
    var lock = nav.wakeLock;
    if (nav.wakeLock && typeof nav.wakeLock.request === "function") {
      var p;
      try {
        p = lock.request("screen");
      } catch (e) {
        p = null;
      }
      if (p && p.then) {
        waking = true;
        p.then(
          function (s) {
            waking = false;
            sentinel = s;
            wakeMethod = "wake-lock";
            stopVideo();
            if (s && s.addEventListener) {
              s.addEventListener("release", function () {
                if (sentinel === s) {
                  sentinel = null;
                  wakeMethod = "none";
                }
              });
            }
          },
          function () {
            waking = false;
            startVideo();
          }
        );
        return;
      }
    }
    startVideo();
  }
  /** A screen not held awake (a TV paused the video, a lock was let go) tries again. */
  function keepWaking() {
    if (wakeMethod === "none") startWake();
    later(keepWaking, 15000);
  }

  /* ---- the screen's refresh rate, measured ---- */

  var raf =
    win.requestAnimationFrame ||
    win.webkitRequestAnimationFrame ||
    win.mozRequestAnimationFrame ||
    null;
  var refreshHz = 0;
  var measuring = false;
  /** The rate a display really has, when the count is within 2 Hz of one (frames get missed). */
  function snapHz(hz) {
    var common = [24, 25, 30, 48, 50, 60, 72, 75, 90, 100, 120, 144, 165, 240];
    for (var i = 0; i < common.length; i++) if (Math.abs(hz - common[i]) <= 2) return common[i];
    return Math.round(hz);
  }
  /** Count the browser's animation frames for two seconds: its display's refresh rate. */
  function measureRefresh() {
    if (!raf || measuring) return;
    measuring = true;
    var frames = 0;
    var start = 0;
    // A hidden page gets no animation frames: give up and measure on the next chance.
    var giveUp = later(function () {
      measuring = false;
    }, 5000);
    function tick() {
      var t = now();
      if (!measuring) return;
      if (!start) {
        start = t;
      } else {
        frames++;
      }
      if (start && t - start >= 2000) {
        measuring = false;
        win.clearTimeout(giveUp);
        var hz = snapHz((frames * 1000) / (t - start));
        if (hz > 0 && hz !== refreshHz) {
          refreshHz = hz;
          if (claimed) beat();
        }
        return;
      }
      raf.call(win, tick);
    }
    raf.call(win, tick);
  }

  /* ---- pictures and how fast they come ---- */

  var stage = doc.body;
  var pic = $("pic");
  var picUrl = null;
  var picBlob = false;
  var frameSize = null;
  var checks = [];
  var arrivals = [];
  var started = now();

  /**
   * Fit the picture to the window, centred. While the full-screen prompt shows, the picture sits
   * above it, a little smaller, so the prompt never covers the claim card's code or QR.
   */
  function place() {
    var s = windowSize();
    var w = pic.naturalWidth || pic.width;
    var h = pic.naturalHeight || pic.height;
    if (!w || !h || !s.width || !s.height) return;
    var band = $("go");
    var below = band && band.style.display === "block" ? band.offsetHeight || 0 : 0;
    var room = Math.max(1, s.height - below);
    var k = Math.min(s.width / w, room / h);
    var dw = Math.round(w * k);
    var dh = Math.round(h * k);
    pic.style.width = dw + "px";
    pic.style.height = dh + "px";
    pic.style.left = Math.round((s.width - dw) / 2) + "px";
    pic.style.top = Math.round((room - dh) / 2) + "px";
  }
  function checked() {
    var t = now();
    checks.push(t);
    while (checks.length && t - checks[0] > 30000) checks.shift();
  }
  /** Pictures brought up to date per second over the last 30 s (a 304 counts: it is current). */
  function picturesPerSecond() {
    if (checks.length < 2) return null;
    var span = checks[checks.length - 1] - checks[0];
    if (span <= 0) return null;
    return Math.round(((checks.length - 1) * 100000) / span) / 100;
  }
  function arrivalMs() {
    if (!arrivals.length) return null;
    var sorted = arrivals.slice().sort(function (a, b) {
      return a - b;
    });
    return Math.round(sorted[Math.floor(sorted.length / 2)]);
  }
  function show(p, askedAt) {
    var img = new Image();
    img.onload = function () {
      var old = picUrl;
      var oldBlob = picBlob;
      img.id = "pic";
      img.alt = altText();
      stage.replaceChild(img, pic);
      pic = img;
      picUrl = p.url;
      picBlob = p.blob;
      if (old && oldBlob) URLS.revokeObjectURL(old);
      place();
      shown = true;
      display($("note"), "none");
      arrivals.push(now() - askedAt);
      if (arrivals.length > 10) arrivals.shift();
      var w = img.naturalWidth || img.width;
      var h = img.naturalHeight || img.height;
      var changed = !frameSize || frameSize.width !== w || frameSize.height !== h;
      frameSize = { width: w, height: h };
      if (changed && claimed) beat();
      render();
    };
    img.onerror = function () {
      if (p.blob) URLS.revokeObjectURL(p.url);
    };
    img.src = p.url;
  }

  /* ---- the screen's state ---- */

  var key = loadKey();
  var claimed = false;
  var code = null;
  var rev = 0;
  var etag = null;
  var shown = false;
  var offline = false;
  var frameFailed = false;
  var restarting = false;
  var problem = null;

  function altText() {
    if (!claimed && code) return "Claim this screen: " + code;
    return claimed ? "The screen" : "Vesper";
  }
  function render() {
    // An image with no picture yet keeps no words: a browser would draw them as text.
    if (pic.getAttribute("src")) pic.alt = altText();
    display($("offline"), offline ? "block" : "none");
    var codeBox = $("code");
    if (!claimed && code && frameFailed) {
      $("code-text").innerHTML = "";
      $("code-text").appendChild(doc.createTextNode(code));
      codeBox.setAttribute("aria-label", "Claim this screen: " + code);
      display(codeBox, "block");
    } else {
      display(codeBox, "none");
    }
    var note = $("note");
    if (problem) {
      note.innerHTML = "";
      note.appendChild(doc.createTextNode(problem));
      display(note, "block");
    } else if (shown || (code && frameFailed)) {
      display(note, "none");
    }
  }

  function profile() {
    var d = devicePixels();
    return { width: d.width, height: d.height, depth: "rgb", refreshSecs: 1, animated: false };
  }
  function browserInfo() {
    var b = browserName();
    var w = windowSize();
    var sw = (win.screen && win.screen.width) || 0;
    var sh = (win.screen && win.screen.height) || 0;
    var info = {
      name: b.name,
      version: b.version,
      os: osName(),
      userAgent: UA.substring(0, 400),
      window: w,
      orientation: w.width >= w.height ? "landscape" : "portrait",
      fullscreen: isFullscreen(),
      canFullscreen: canFullscreen,
      wake: wakeMethod,
      installed: standalone()
    };
    if (sw > 0 && sh > 0) info.screen = { width: sw, height: sh };
    if (refreshHz > 0) info.refreshHz = refreshHz;
    var pps = picturesPerSecond();
    if (pps !== null) info.fps = pps;
    var ms = arrivalMs();
    if (ms !== null) info.frameMs = ms;
    if (frameSize) info.frame = frameSize;
    return info;
  }
  function displayInfo() {
    var d = devicePixels();
    return {
      kind: "browser",
      mode: { width: d.width, height: d.height, refreshHz: refreshHz },
      modes: [],
      pixelRatio: Math.round(ratio() * 100) / 100,
      browser: browserInfo()
    };
  }

  function enrol(then) {
    request(
      "POST",
      "/api/v1/enrol",
      { body: { key: key, profile: profile(), version: VERSION, display: displayInfo() } },
      function (status, x) {
        var j = parse(x.responseText);
        if (status === 200 && j) {
          offline = false;
          problem = null;
          if (j.claimed) {
            claimed = true;
            code = null;
          } else if (j.code) {
            claimed = false;
            code = String(j.code);
          }
          render();
          if (then) then();
          return;
        }
        if (status === 0) {
          offline = true;
          render();
          later(function () {
            enrol(then);
          }, RETRY_MS);
          return;
        }
        problem = j && j.error ? "The hub says: " + j.error : "The hub did not take this screen (" + status + ")";
        render();
        later(function () {
          enrol(then);
        }, BEAT_MS);
      }
    );
  }

  /** The hub forgot this screen (or never knew its key): a new key, and enrol again. */
  function startOver() {
    if (restarting) return;
    restarting = true;
    store.remove(KEY_NAME);
    key = loadKey();
    etag = null;
    claimed = false;
    code = null;
    enrol(function () {
      restarting = false;
    });
  }

  function frameLoop() {
    if (restarting) {
      later(frameLoop, FRAME_MS);
      return;
    }
    var askedAt = now();
    request("GET", "/api/v1/screen/frame", { key: key, etag: etag, binary: true }, function (status, x) {
      var tag = status === 200 ? x.getResponseHeader("ETag") : null;
      // WebKit hands the page a 200 for the hub's 304, from its own copy: the same tag is the
      // same picture, so it is not decoded and shown again.
      if (status === 200 && tag && tag === etag) status = 304;
      if (status === 200) {
        offline = false;
        frameFailed = false;
        etag = tag;
        checked();
        var p = pictureOf(x);
        if (p) show(p, askedAt);
        // A new picture while waiting may be the screen itself: it was just claimed.
        if (!claimed) checkState(null);
        render();
        later(frameLoop, Math.max(0, FRAME_MS - (now() - askedAt)));
      } else if (status === 304) {
        offline = false;
        frameFailed = false;
        checked();
        render();
        later(frameLoop, Math.max(0, FRAME_MS - (now() - askedAt)));
      } else if (status === 401) {
        startOver();
        later(frameLoop, FRAME_MS);
      } else if (status === 0) {
        offline = true;
        render();
        later(frameLoop, RETRY_MS);
      } else {
        // A screen whose hub does not send its picture (it is restarting behind a proxy, or failing)
        // shows an old one, and says so. Before it is claimed the code is drawn here instead.
        if (claimed) offline = true;
        frameFailed = true;
        render();
        later(frameLoop, RETRY_MS);
      }
    });
  }

  /** What the hub says this key is now: a screen (claimed), waiting (its code), or unknown. */
  function checkState(then) {
    request("GET", "/api/v1/screen", { key: key }, function (status, x) {
      var j = parse(x.responseText);
      if (status === 200 && j) {
        var was = claimed;
        claimed = true;
        code = null;
        rev = typeof j.rev === "number" ? j.rev : rev;
        if (!was) beat();
      } else if (status === 403 && j && j.code) {
        claimed = false;
        code = String(j.code);
      } else if (status === 401) {
        startOver();
      }
      render();
      if (then) then();
    });
  }
  function stateLoop() {
    if (restarting) {
      later(stateLoop, PENDING_STATE_MS);
      return;
    }
    checkState(function () {
      later(stateLoop, claimed ? BEAT_MS : PENDING_STATE_MS);
    });
  }

  var lastBeat = 0;
  function beat() {
    if (!claimed || restarting) return;
    lastBeat = now();
    var d = devicePixels();
    request(
      "POST",
      "/api/v1/screen/heartbeat",
      {
        key: key,
        body: {
          version: VERSION,
          page: "",
          rev: rev,
          width: d.width,
          height: d.height,
          uptimeSecs: Math.round((now() - started) / 1000),
          display: displayInfo()
        }
      },
      function (status) {
        if (status === 401) startOver();
      }
    );
  }
  function beatLoop() {
    if (now() - lastBeat >= BEAT_MS - 500) beat();
    later(beatLoop, 1000);
  }

  /** After an upgrade of the hub, load the new page (at most once in ten minutes). */
  function healthLoop() {
    request("GET", "/api/v1/health", {}, function (status, x) {
      var j = parse(x.responseText);
      if (status === 200 && j && j.version && String(j.version) !== VERSION) {
        var last = Number(store.get(RELOADED_NAME) || 0);
        if (now() - last > HEALTH_MS) {
          store.set(RELOADED_NAME, String(now()));
          win.location.reload();
          return;
        }
      }
      later(healthLoop, HEALTH_MS);
    });
  }

  /* ---- turned and resized: say so once it settles ---- */

  var settle = null;
  function resized() {
    place();
    if (settle) win.clearTimeout(settle);
    settle = later(function () {
      settle = null;
      showControls();
      measureRefresh();
      if (claimed) beat();
      else enrol(null);
    }, SETTLE_MS);
  }

  /* ---- the full-screen prompt, the home-screen note, the corner button, the cursor ---- */

  var asked = store.get(ASKED_NAME) === "1";
  var homeSaid = store.get(HOME_NAME) === "1";
  var go = $("go");
  var corner = $("corner");

  function setText(id, text) {
    var el = $(id);
    el.innerHTML = "";
    el.appendChild(doc.createTextNode(text));
  }
  function showControls() {
    setControls();
    place();
  }
  function setControls() {
    var full = isFullscreen();
    if (canFullscreen) {
      if (!asked && !full) {
        setText("go-text", "Tap for full screen");
        setText("go-small", "Or press OK on the remote");
        display(go, "block");
        display(corner, "none");
        try {
          go.focus();
        } catch (e) {
          /* nothing to focus */
        }
        return;
      }
      display(go, "none");
      display(corner, full ? "none" : "block");
      return;
    }
    display(corner, "none");
    if (!homeSaid && !standalone() && !full) {
      setText("go-text", "Add to Home Screen for full screen");
      setText(
        "go-small",
        /iPhone|iPad|iPod/.test(UA) ? "In Safari: Share, then Add to Home Screen. Tap to close." : "From the browser's menu. Tap to close."
      );
      display(go, "block");
      return;
    }
    display(go, "none");
  }
  /** A tap (or OK on a remote): full screen and wake, both of which want a gesture. */
  function tapped() {
    if (canFullscreen) {
      asked = true;
      store.set(ASKED_NAME, "1");
      goFullscreen();
    } else {
      homeSaid = true;
      store.set(HOME_NAME, "1");
    }
    startWake();
    display(go, "none");
    place();
    later(showControls, 600);
  }
  on(go, "click", tapped);
  on(corner, "click", function () {
    goFullscreen();
    startWake();
  });
  var fsEvents = ["fullscreenchange", "webkitfullscreenchange", "mozfullscreenchange", "MSFullscreenChange"];
  for (var i = 0; i < fsEvents.length; i++) {
    on(doc, fsEvents[i], function () {
      showControls();
      if (claimed) beat();
    });
  }
  // Any touch or key retries waking a screen that is not held awake yet.
  function anyGesture() {
    if (wakeMethod === "none") startWake();
  }
  on(doc, "touchend", anyGesture);
  on(doc, "click", anyGesture);
  on(doc, "keydown", function (e) {
    var k = e.keyCode || e.which;
    // OK on a remote is Enter; on the focused prompt it is the prompt's own click.
    if ((k === 13 || k === 32) && go.style.display === "block" && e.target !== go) {
      tapped();
      return;
    }
    anyGesture();
  });

  var idleTimer = null;
  function moved() {
    root.className = root.className.replace(/\bidle\b/g, "").replace(/^\s+|\s+$/g, "");
    if (idleTimer) win.clearTimeout(idleTimer);
    idleTimer = later(function () {
      if (!/\bidle\b/.test(root.className)) root.className = (root.className + " idle").replace(/^\s+/, "");
    }, IDLE_MS);
  }
  on(doc, "mousemove", moved);
  on(doc, "mousedown", moved);

  /** Back on screen: a wake lock is let go whenever the page is hidden, so ask again. */
  function visibility() {
    var hidden = doc.hidden === true || doc.webkitHidden === true;
    if (!hidden) {
      startWake();
      measureRefresh();
    }
  }
  on(doc, "visibilitychange", visibility);
  on(doc, "webkitvisibilitychange", visibility);
  on(win, "resize", resized);
  on(win, "orientationchange", resized);

  /* ---- start ---- */

  render();
  showControls();
  moved();
  measureRefresh();
  // Try to keep the screen awake at once; a browser that wants a gesture for it gets one from
  // the first tap (the prompt asks for one).
  startWake();
  later(keepWaking, 15000);
  enrol(function () {
    frameLoop();
    stateLoop();
    beatLoop();
    later(healthLoop, HEALTH_MS);
  });

  // For the tests and for a person at the console: what the screen is doing.
  win.vesperScreen = {
    state: function () {
      return {
        claimed: claimed,
        code: code,
        offline: offline,
        wake: wakeMethod,
        fullscreen: isFullscreen(),
        canFullscreen: canFullscreen,
        frame: frameSize,
        info: browserInfo()
      };
    }
  };
})();
