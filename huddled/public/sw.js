// App shell only: no offline actions. /api/ is never cached.
const CACHE = "huddle-v1";
self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (e) => e.waitUntil(caches.keys().then((ks) => Promise.all(ks.filter((k) => k !== CACHE).map((k) => caches.delete(k)))).then(() => self.clients.claim())));
self.addEventListener("fetch", (e) => {
  const u = new URL(e.request.url);
  if (e.request.method !== "GET" || u.origin !== location.origin || u.pathname.startsWith("/api/")) return;
  const fetchAndKeep = () => fetch(e.request).then((r) => (r.ok && caches.open(CACHE).then((c) => c.put(e.request, r.clone())), r));
  // The page itself goes network-first (a new build must show); hashed assets are immutable, so cache-first.
  e.respondWith(e.request.mode === "navigate" ? fetchAndKeep().catch(() => caches.match(e.request)) : caches.match(e.request).then((m) => m ?? fetchAndKeep()));
});
