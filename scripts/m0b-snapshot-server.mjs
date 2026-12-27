import http from "node:http";
import os from "node:os";

const PORT = Number(process.env.M0B_PORT || 17890);
const HOST = process.env.M0B_HOST || "0.0.0.0";
const TOKEN = process.env.M0B_TOKEN || "m0b-local-token";

const now = new Date().toISOString().replace(/\.\d{3}Z$/, "Z");

const snapshot = {
  schema_version: 1,
  generated_at: now,
  community: {
    stats: {
      topics_count: 101978,
      posts_count: 838976,
      users_count: 168723,
      active_users_last_day: 1410,
      posts_last_day: 602,
    },
    latest_topics: [
      {
        id: 616776,
        title: "TRAE 2026 年终回顾社区嘉年华",
        category: "福利活动",
        replies: 19,
        views: 1505,
        likes: 1164,
        created_at: "2026-12-23T03:51:31Z",
        last_posted_at: "2026-12-27T11:14:06Z",
        url: "https://forum.trae.cn/t/topic/616776",
      },
    ],
    hot_topics: [
      {
        id: 616776,
        title: "TRAE 2026 年终回顾社区嘉年华",
        category: "福利活动",
        replies: 19,
        views: 1505,
        likes: 1164,
        created_at: "2026-12-23T03:51:31Z",
        last_posted_at: "2026-12-27T11:14:06Z",
        url: "https://forum.trae.cn/t/topic/616776",
      },
    ],
  },
  activities: {
    stats: {
      total: 100,
      live: 11,
      upcoming: 0,
      past: 89,
      months: 15,
    },
    monthly: [{ month: "2026-12", count: 10 }],
    live: [
      {
        topic_id: 616776,
        title: "TRAE 2026 年终回顾社区嘉年华",
        tag: "福利活动",
        status: "live",
        start: "2026-12-23",
        end: null,
        views: 1505,
        posts: 263,
        pinned: true,
        url: "https://forum.trae.cn/t/topic/616776",
      },
    ],
    upcoming: [],
    recent_past: [],
  },
  personal: {
    status: "ok",
    username: "TRAE-小阳",
    trust_level: 4,
    unread_notifications: 2,
    unread_private_messages: 1,
    likes_received: 7269,
    likes_given: 267,
    post_count: 1612,
    topic_count: 188,
    days_visited: 286,
    checked_at: now,
    alerts: [
      {
        id: 9000001,
        type: "replied",
        title: "有人回复了你的话题",
        topic_id: 616776,
        created_at: now,
        read: false,
        url: "https://forum.trae.cn/t/topic/616776",
      },
    ],
  },
  health: {
    stale: false,
    last_success_at: now,
    sources: {
      forum_public: "ok",
      forum_private: "ok",
    },
    errors: [],
  },
};

function sendJson(req, res, status, payload) {
  const body = JSON.stringify(payload);
  res.writeHead(status, {
    "Content-Type": "application/json; charset=utf-8",
    "Cache-Control": "no-store",
    "Content-Length": Buffer.byteLength(body),
  });
  res.end(body);
  console.log(`[m0b] ${req.method} ${req.url} -> ${status} (${req.socket.remoteAddress || "?"})`);
}

const server = http.createServer((req, res) => {
  const url = new URL(req.url || "/", `http://${req.headers.host || "localhost"}`);

  if (req.method !== "GET") {
    return sendJson(req, res, 405, {
      error: { code: "method_not_allowed", message: "only GET is supported" },
    });
  }

  if (url.pathname === "/api/v1/health") {
    return sendJson(req, res, 200, {
      status: "ok",
      version: "m0b-sample",
      last_success_at: snapshot.health.last_success_at,
    });
  }

  if (url.pathname === "/api/v1/snapshot") {
    if (TOKEN && req.headers["x-device-token"] !== TOKEN) {
      return sendJson(req, res, 401, {
        error: { code: "unauthorized", message: "missing or invalid device token" },
      });
    }
    return sendJson(req, res, 200, snapshot);
  }

  return sendJson(req, res, 404, {
    error: { code: "not_found", message: "not found" },
  });
});

server.listen(PORT, HOST, () => {
  console.log("[m0b] temporary snapshot server started");
  console.log(`[m0b] bind: ${HOST}:${PORT}`);
  console.log(`[m0b] token: ${TOKEN ? "(configured, not printed)" : "(disabled)"}`);
  const interfaces = os.networkInterfaces();
  const addresses = [];
  for (const list of Object.values(interfaces)) {
    for (const item of list || []) {
      if (item.family === "IPv4" && !item.internal) {
        addresses.push(item.address);
      }
    }
  }
  for (const address of addresses) {
    console.log(`[m0b] snapshot: http://${address}:${PORT}/api/v1/snapshot`);
  }
  if (addresses.length === 0) {
    console.log("[m0b] no LAN IPv4 address detected");
  }
  console.log("[m0b] sample data only; this is not live forum data");
});

server.on("error", (error) => {
  console.error("[m0b] server error:", error.message);
  process.exitCode = 1;
});

process.on("SIGINT", () => {
  server.close(() => process.exit(0));
});
