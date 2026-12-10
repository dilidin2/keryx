// keryx overlay: WS consumer, alert queue, doodle SVG shapes, sounds, media.
(function () {
  "use strict";

  var INK = "#23232b";

  // Hand-drawn doodle shapes, one per event type. viewBox 0 0 120 120.
  // Pattern: offset accent stroke behind, wobbly main path, sparkle accents.
  function sparkle(x, y, s, cls) {
    var t = "translate(" + x + " " + y + ") scale(" + s + ")";
    return '<path class="sp ' + (cls || "sp1") + '" transform="' + t + '"' +
      ' d="M0 -9 Q1.5 -1.5 9 0 Q1.5 1.5 0 9 Q-1.5 1.5 -9 0 Q-1.5 -1.5 0 -9 Z" fill="ACCENT"/>';
  }
  function dash(x, y, rot, cls) {
    var t = "translate(" + x + " " + y + ") rotate(" + rot + ")";
    return '<path class="sp ' + (cls || "sp2") + '" transform="' + t + '"' +
      ' d="M-6 0 L6 0" stroke="ACCENT" stroke-width="4" stroke-linecap="round" fill="none"/>';
  }
  function shapeSvg(accent, body) {
    var s = body
      .replace(/ACCENT/g, accent);
    return '<svg viewBox="0 0 120 120" xmlns="http://www.w3.org/2000/svg">' + s + "</svg>";
  }

  var SHAPES = {
    // star: follow
    follow: shapeSvg("#ffd21f",
      '<path d="M63 16 L77 45 L110 50 L85 72 L93 105 L60 88 L28 104 L37 71 L11 48 L46 44 Z" fill="none" stroke="ACCENT" stroke-width="7" stroke-linejoin="round" transform="translate(4 4)"/>' +
      '<path d="M60 14 L74 45 L108 49 L83 71 L91 103 L60 87 L29 102 L38 70 L13 47 L46 43 Z" fill="#fff" stroke="' + INK + '" stroke-width="5" stroke-linejoin="round"/>' +
      sparkle(102, 22, 1.1) + sparkle(18, 84, 0.8, "sp2") + dash(30, 20, -30, "sp3")),
    // crown: sub
    sub: shapeSvg("#35b6ff",
      '<path d="M24 90 L27 34 L46 56 L60 22 L76 56 L95 34 L98 90 C80 98 42 98 24 90 Z" fill="none" stroke="ACCENT" stroke-width="7" stroke-linejoin="round" transform="translate(4 4)"/>' +
      '<path d="M22 88 L26 32 L45 55 L60 20 L77 55 L96 32 L100 88 C80 97 42 97 22 88 Z" fill="#fff" stroke="' + INK + '" stroke-width="5" stroke-linejoin="round"/>' +
      '<path d="M32 84 Q60 94 88 84" fill="none" stroke="' + INK + '" stroke-width="4" stroke-linecap="round"/>' +
      sparkle(104, 40, 1.0) + sparkle(14, 60, 0.7, "sp2") + dash(24, 16, 20, "sp3")),
    // shield: raid
    raid: shapeSvg("#ff8a2a",
      '<path d="M60 14 L100 28 C100 62 88 92 60 108 C32 92 20 62 20 28 Z" fill="none" stroke="ACCENT" stroke-width="7" stroke-linejoin="round" transform="translate(4 4)"/>' +
      '<path d="M60 12 L98 26 C98 60 87 90 60 106 C33 90 22 60 22 26 Z" fill="#fff" stroke="' + INK + '" stroke-width="5" stroke-linejoin="round"/>' +
      '<path d="M60 34 L60 78 M42 52 L60 34 L78 52" fill="none" stroke="' + INK + '" stroke-width="5" stroke-linecap="round" stroke-linejoin="round"/>' +
      sparkle(104, 16, 1.0) + sparkle(16, 96, 0.8, "sp2") + dash(96, 100, -20, "sp3")),
    // gem: cheer
    cheer: shapeSvg("#ffd21f",
      '<path d="M60 14 L100 52 L60 106 L20 52 Z" fill="none" stroke="ACCENT" stroke-width="7" stroke-linejoin="round" transform="translate(4 4)"/>' +
      '<path d="M60 12 L98 50 L60 104 L22 50 Z" fill="#8a3cf0" stroke="' + INK + '" stroke-width="5" stroke-linejoin="round"/>' +
      '<path d="M22 50 L98 50 M60 12 L48 50 L60 104 M60 12 L72 50 L60 104" fill="none" stroke="#c9a4ff" stroke-width="3" stroke-linejoin="round"/>' +
      sparkle(106, 88, 1.0) + sparkle(14, 86, 0.8, "sp2") + dash(104, 18, 35, "sp3")),
    // speech bubble: trigger
    trigger: shapeSvg("#ff4fa3",
      '<path d="M26 24 Q60 16 94 24 Q104 27 102 38 L100 64 Q98 74 88 74 L66 74 L50 94 L52 74 L32 74 Q22 74 21 64 L19 38 Q17 27 26 24 Z" fill="none" stroke="ACCENT" stroke-width="7" stroke-linejoin="round" transform="translate(4 4)"/>' +
      '<path d="M24 22 Q60 15 92 22 Q102 25 100 36 L98 62 Q96 72 86 72 L64 72 L48 92 L50 72 L32 72 Q22 72 21 62 L19 36 Q17 25 24 22 Z" fill="#fff" stroke="' + INK + '" stroke-width="5" stroke-linejoin="round"/>' +
      '<circle cx="42" cy="47" r="4" fill="' + INK + '"/><circle cx="60" cy="47" r="4" fill="' + INK + '"/><circle cx="78" cy="47" r="4" fill="' + INK + '"/>' +
      sparkle(106, 12, 1.0) + sparkle(12, 92, 0.8, "sp2") + dash(20, 12, -15, "sp3")),
    // gift: redeem
    redeem: shapeSvg("#35d07f",
      '<path d="M26 52 L94 52 L94 96 Q94 102 88 102 L32 102 Q26 102 26 96 Z" fill="none" stroke="ACCENT" stroke-width="7" stroke-linejoin="round" transform="translate(4 4)"/>' +
      '<path d="M28 54 L92 54 L92 96 Q92 100 87 100 L33 100 Q28 100 28 96 Z" fill="#fff" stroke="' + INK + '" stroke-width="5" stroke-linejoin="round"/>' +
      '<path d="M20 38 L100 38 L100 54 L20 54 Z" fill="#fff" stroke="' + INK + '" stroke-width="5" stroke-linejoin="round"/>' +
      '<path d="M60 38 L60 100 M60 38 C50 18 30 22 40 34 M60 38 C70 18 90 22 80 34" fill="none" stroke="' + INK + '" stroke-width="4" stroke-linecap="round"/>' +
      sparkle(108, 70, 1.0) + sparkle(12, 76, 0.8, "sp2") + dash(16, 20, 25, "sp3")),
    // hammer: ban
    ban: shapeSvg("#ff4444",
      '<path d="M30 26 L88 24 L98 40 L88 56 L30 54 Z M52 56 L46 102 L66 102 L62 56 Z" fill="none" stroke="ACCENT" stroke-width="7" stroke-linejoin="round" transform="translate(4 4)"/>' +
      '<path d="M32 28 L86 26 L96 40 L86 54 L32 52 Z" fill="#ff4444" stroke="' + INK + '" stroke-width="5" stroke-linejoin="round"/>' +
      '<path d="M54 54 L48 100 L64 100 L60 54 Z" fill="#fff" stroke="' + INK + '" stroke-width="5" stroke-linejoin="round"/>' +
      sparkle(106, 84, 1.0) + sparkle(16, 78, 0.8, "sp2") + dash(20, 14, -25, "sp3")),
    // open padlock: unban
    unban: shapeSvg("#2ad4c3",
      '<path d="M34 56 L86 56 Q92 56 92 62 L92 96 Q92 102 86 102 L34 102 Q28 102 28 96 L28 62 Q28 56 34 56 Z M44 56 L44 38 Q44 18 62 18 Q80 18 80 34 L80 42" fill="none" stroke="ACCENT" stroke-width="7" stroke-linejoin="round" transform="translate(4 4)"/>' +
      '<path d="M36 58 L84 58 Q90 58 90 64 L90 94 Q90 100 84 100 L36 100 Q30 100 30 94 L30 64 Q30 58 36 58 Z" fill="#fff" stroke="' + INK + '" stroke-width="5" stroke-linejoin="round"/>' +
      '<path d="M46 56 L46 40 Q46 22 62 22 Q78 22 78 36 L78 44" fill="none" stroke="' + INK + '" stroke-width="5" stroke-linecap="round"/>' +
      '<circle cx="60" cy="74" r="5" fill="' + INK + '"/><path d="M60 78 L60 88" stroke="' + INK + '" stroke-width="4" stroke-linecap="round"/>' +
      sparkle(104, 20, 1.0) + sparkle(14, 88, 0.8, "sp2") + dash(102, 96, 15, "sp3")),
    // crystal ball: prediction
    prediction: shapeSvg("#35b6ff",
      '<path d="M60 20 C84 20 98 40 98 58 C98 78 82 92 60 92 C38 92 22 78 22 58 C22 40 36 20 60 20 Z" fill="none" stroke="ACCENT" stroke-width="7" stroke-linejoin="round" transform="translate(4 4)"/>' +
      '<path d="M60 18 C82 18 96 38 96 57 C96 77 81 90 60 90 C39 90 24 77 24 57 C24 38 38 18 60 18 Z" fill="#fff" stroke="' + INK + '" stroke-width="5" stroke-linejoin="round"/>' +
      '<path d="M40 90 L34 104 L86 104 L80 90 Z" fill="#8a3cf0" stroke="' + INK + '" stroke-width="5" stroke-linejoin="round"/>' +
      '<path d="M42 42 Q48 32 60 31" fill="none" stroke="#bfe6ff" stroke-width="4" stroke-linecap="round"/>' +
      sparkle(104, 24, 1.0) + sparkle(16, 26, 0.8, "sp2") + dash(100, 100, -20, "sp3"))
  };

  var ACCENTS = {
    follow: "#ffd21f", sub: "#35b6ff", raid: "#ff8a2a", cheer: "#ffd21f",
    trigger: "#ff4fa3", redeem: "#35d07f", ban: "#ff4444", unban: "#2ad4c3",
    prediction: "#35b6ff"
  };

  // Default English text templates; overridable via window.keryxTexts.
  var TEXTS = {
    follow: "{user} just followed!",
    sub: "{user} just subscribed!",
    raid: "{user} is raiding with {count} viewers!",
    cheer: "{user} just cheered {count} bits!",
    trigger: "{user}: {message}",
    redeem: "{user} redeemed: {reward}",
    ban: "{user} has been banned!",
    unban: "{user} has been unbanned!",
    prediction: "Prediction: {title}"
  };

  var HOLD_MS = 4200;   // how long an alert stays on screen
  var EXIT_MS = 420;    // exit animation duration

  var stage = document.getElementById("stage");
  var shapeEl = document.getElementById("shape");
  var textEl = document.getElementById("text");
  var queue = [];
  var showing = false;

  function fillStr(t, d) {
    return t
      .replace(/\{count\}/g, d.count != null ? d.count : (d.viewers != null ? d.viewers : (d.bits != null ? d.bits : "")))
      .replace(/\{title\}/g, d.title || "")
      .replace(/\{message\}/g, d.message || "")
      .replace(/\{reward\}/g, d.reward || "");
  }

  // Text line: prefer the server-rendered `text` (config texts: block),
  // fall back to the built-in English templates (standalone mode).
  function buildText(d) {
    textEl.textContent = "";
    textEl.style.setProperty("--accent", ACCENTS[d.type] || "#ffd21f");
    var name = d.display_name || d.from_user || d.user || "";
    var server = typeof d.text === "string" && d.text.trim() ? d.text : null;
    if (server) {
      var idx = name ? server.indexOf(name) : -1;
      if (idx >= 0) {
        if (idx > 0) textEl.appendChild(document.createTextNode(server.slice(0, idx)));
        var u = document.createElement("span");
        u.className = "user";
        u.textContent = name;
        textEl.appendChild(u);
        if (idx + name.length < server.length) {
          textEl.appendChild(document.createTextNode(server.slice(idx + name.length)));
        }
        return;
      }
      textEl.appendChild(document.createTextNode(server));
      return;
    }
    var t = (window.keryxTexts && window.keryxTexts[d.type]) || TEXTS[d.type] || "";
    var parts = t.split("{user}");
    var user = document.createElement("span");
    user.className = "user";
    user.textContent = name || "?";
    if (parts.length === 2) {
      if (parts[0]) textEl.appendChild(document.createTextNode(fillStr(parts[0], d)));
      textEl.appendChild(user);
      textEl.appendChild(document.createTextNode(fillStr(parts[1], d)));
    } else {
      textEl.appendChild(document.createTextNode(fillStr(t, d)));
    }
  }

  function renderShape(d) {
    shapeEl.innerHTML = "";
    if (d.media) {
      var ext = (d.media.split(".").pop() || "").toLowerCase();
      var url = "/media/" + encodeURIComponent(d.media);
      var node;
      if (ext === "webm" || ext === "mp4") {
        node = document.createElement("video");
        node.autoplay = true; node.muted = true; node.playsInline = true;
      } else {
        node = document.createElement("img");
      }
      node.onerror = function () { shapeEl.innerHTML = SHAPES[d.type] || ""; };
      node.src = url;
      shapeEl.appendChild(node);
      return;
    }
    shapeEl.innerHTML = SHAPES[d.type] || "";
  }

  function renderPrediction(d) {
    var wrap = document.createElement("div");
    wrap.className = "pred-outcomes";
    (d.outcomes || []).forEach(function (o) {
      var row = document.createElement("div");
      row.className = "pred-row";
      var dot = document.createElement("span");
      dot.className = "pred-dot";
      dot.style.background = o.color || "#888";
      var title = document.createElement("span");
      title.textContent = o.title || o.id || "";
      var users = document.createElement("span");
      users.className = "users";
      users.textContent = (o.users != null ? o.users : 0) + (o.channel_points != null ? " / " + o.channel_points : "");
      row.appendChild(dot); row.appendChild(title); row.appendChild(users);
      wrap.appendChild(row);
    });
    textEl.appendChild(wrap);
  }

  function showAlert(d) {
    stage.classList.remove("hide");
    stage.classList.add("show");
    renderShape(d);
    buildText(d);
    if (d.type === "prediction" && d.outcomes) renderPrediction(d);
    if (d.sound) playSound(d.sound);
    setTimeout(function () {
      stage.classList.add("hide");
      setTimeout(function () {
        stage.classList.remove("show", "hide");
        shapeEl.innerHTML = "";
        textEl.textContent = "";
        showing = false;
        pump();
      }, EXIT_MS);
    }, HOLD_MS);
  }

  function pump() {
    if (showing || !queue.length) return;
    showing = true;
    showAlert(queue.shift());
  }

  function enqueue(d) {
    if (!d || typeof d.type !== "string" || !SHAPES[d.type]) return; // ignore unknown types
    queue.push(d);
    pump();
  }

  function playSound(name) {
    try {
      var a = new Audio("/sounds/" + encodeURIComponent(name));
      a.play().catch(function () { /* missing file degrades silently */ });
    } catch (e) { /* ignore */ }
  }

  // Position API, called by the server-injected script after load.
  window.keryxSetPosition = function (pos) {
    var ok = ["top-left", "top-right", "bottom-left", "bottom-right", "center"];
    document.body.className = "pos-" + (ok.indexOf(pos) >= 0 ? pos : "bottom-right");
  };

  // WS with exponential backoff reconnect.
  var backoff = 1000;
  function connect() {
    var ws;
    try {
      ws = new WebSocket((location.protocol === "https:" ? "wss://" : "ws://") + location.host + "/ws");
    } catch (e) { setTimeout(connect, backoff); return; }
    ws.onopen = function () { backoff = 1000; };
    ws.onmessage = function (ev) {
      var d;
      try { d = JSON.parse(ev.data); } catch (e) { return; }
      enqueue(d);
    };
    ws.onclose = function () {
      setTimeout(connect, backoff);
      backoff = Math.min(backoff * 2, 30000);
    };
    ws.onerror = function () { ws.close(); };
  }

  // Test hook for manual browser checks.
  window.keryxEnqueue = enqueue;

  // Static test mode: /overlay?test cycles fake events, no WS.
  if (location.search.indexOf("test") >= 0) {
    var demo = [
      { type: "follow", user: "mario", display_name: "Mario", ts: 0 },
      { type: "sub", user: "luigi", display_name: "Luigi", tier: 1000, ts: 0 },
      { type: "raid", from_user: "yoshi", display_name: "Yoshi", viewers: 42, ts: 0 },
      { type: "cheer", user: "peach", display_name: "Peach", bits: 500, ts: 0 },
      { type: "trigger", user: "toad", display_name: "Toad", keyword: "pogchamp", message: "pogchamp!", ts: 0 },
      { type: "redeem", user: "bowser", display_name: "Bowser", reward: "Drink water", ts: 0 },
      { type: "ban", user: "golem", display_name: "Golem", moderator: "mods", is_permanent: true, ts: 0 },
      { type: "unban", user: "golem", display_name: "Golem", moderator: "mods", ts: 0 },
      { type: "prediction", phase: "end", title: "Will speedrun work?", winning_outcome_id: "a",
        outcomes: [{ id: "a", title: "Yes", color: "blue", users: 120, channel_points: 5000 },
                   { id: "b", title: "No", color: "red", users: 40, channel_points: 1500 }], ts: 0 },
      { type: "unknown_future_type", user: "x", display_name: "X" },
      { type: "cheer", user: "anonymous", display_name: "Anonymous", bits: 100, is_anonymous: true,
        media: "missing.gif", sound: "missing.wav", ts: 0 }
    ];
    var i = 0;
    setInterval(function () { enqueue(demo[i++ % demo.length]); }, 3000);
  } else {
    connect();
  }
})();