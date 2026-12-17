// App shell only: no offline actions. /api/ is never cached.
const CACHE = "huddle-v1";
self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (e) => e.waitUntil(caches.keys().then((ks) => Promise.all(ks.filter((k) => k !== CACHE).map((k) => caches.delete(k)))).then(() => self.clients.claim())));
self.addEventListener("fetch", (e) => {
  const u = new URL(e.request.url);
  if (e.request.method !== "GET" || u.origin !== location.origin || u.pathname.startsWith("/api/") || e.request.cache === "no-store") return; // no-store: the new-build check (transport.ts)
  const fetchAndKeep = () => fetch(e.request).then((r) => (r.ok && caches.open(CACHE).then((c) => c.put(e.request, r.clone())), r));
  // The page itself goes network-first (a new build must show); hashed assets are immutable, so cache-first.
  e.respondWith(e.request.mode === "navigate" ? fetchAndKeep().catch(() => caches.match(e.request)) : caches.match(e.request).then((m) => m ?? fetchAndKeep()));
});

// Web Push (#128): huddled sends {title, body, id}; iOS needs a notification shown for every push.
self.addEventListener("push", (e) => {
  let d = {};
  try { d = e.data?.json() ?? {}; } catch { /* not JSON */ }
  e.waitUntil(self.registration.showNotification(d.title || "Agent Huddle", { body: d.body || "", tag: d.id, data: { id: d.id }, icon: "/icon-192.png" }));
});
// Tap: show that agent, in the open page if there is one.
self.addEventListener("notificationclick", (e) => {
  e.notification.close();
  const id = e.notification.data?.id;
  e.waitUntil(self.clients.matchAll({ type: "window", includeUncontrolled: true }).then((cs) => {
    if (cs[0]) return cs[0].postMessage({ open: id }), cs[0].focus();
    return self.clients.openWindow(id ? `/?s=${encodeURIComponent(id)}` : "/");
  }));
});
