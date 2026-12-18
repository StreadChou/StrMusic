const MOBILE_VIEWPORT = [
  "width=device-width",
  "initial-scale=1.0",
  "maximum-scale=1.0",
  "minimum-scale=1.0",
  "user-scalable=no",
  "viewport-fit=cover",
].join(", ");

export function installMobileViewportGuards() {
  const viewport = document.querySelector('meta[name="viewport"]');
  const previousViewport = viewport?.getAttribute("content") || "";
  viewport?.setAttribute("content", MOBILE_VIEWPORT);

  let lastTouchEnd = 0;
  let lastTouchX = 0;
  let lastTouchY = 0;

  function blockGesture(event) {
    event.preventDefault();
  }

  function blockDoubleTap(event) {
    const touch = event.changedTouches?.[0];
    if (!touch) return;
    // These controls disable double-tap zoom with touch-action and need consecutive taps.
    if (event.target.closest?.("[data-rapid-taps] button")) {
      lastTouchEnd = 0;
      return;
    }
    const now = Date.now();
    const closeInTime = now - lastTouchEnd <= 320;
    const closeInSpace = Math.hypot(touch.clientX - lastTouchX, touch.clientY - lastTouchY) < 28;
    if (closeInTime && closeInSpace) event.preventDefault();
    lastTouchEnd = now;
    lastTouchX = touch.clientX;
    lastTouchY = touch.clientY;
  }

  document.addEventListener("gesturestart", blockGesture, { passive: false });
  document.addEventListener("gesturechange", blockGesture, { passive: false });
  document.addEventListener("gestureend", blockGesture, { passive: false });
  document.addEventListener("touchend", blockDoubleTap, { passive: false });

  return () => {
    viewport?.setAttribute("content", previousViewport);
    document.removeEventListener("gesturestart", blockGesture);
    document.removeEventListener("gesturechange", blockGesture);
    document.removeEventListener("gestureend", blockGesture);
    document.removeEventListener("touchend", blockDoubleTap);
  };
}
