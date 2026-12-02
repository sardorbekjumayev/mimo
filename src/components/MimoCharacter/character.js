/**
 * Renders the 3D-inspired white rounded Mimo character and manages
 * lightweight idle blink animations + click vs drag detection.
 */
export function createMimoCharacter(container, { onToggleMenu, onDragStart }) {
  const root = document.createElement("div");
  root.className = "mimo-character";
  root.dataset.state = "idle";
  root.dataset.blinking = "false";
  root.dataset.mic = "off";
  root.setAttribute("role", "button");
  root.setAttribute("tabindex", "0");
  root.setAttribute("aria-label", "Mimo companion — click to toggle menu, drag to move");

  root.innerHTML = `
    <div class="mimo-body-wrap">
      <svg class="mimo-svg" viewBox="0 0 120 120" xmlns="http://www.w3.org/2000/svg" aria-hidden="true">
        <defs>
          <radialGradient id="mimoBodyGrad" cx="36%" cy="28%" r="72%" fx="32%" fy="24%">
            <stop offset="0%" stop-color="#ffffff" />
            <stop offset="48%" stop-color="#f7f9fd" />
            <stop offset="80%" stop-color="#e5ecf5" />
            <stop offset="100%" stop-color="#cfd9e8" />
          </radialGradient>

          <radialGradient id="mimoEarGrad" cx="35%" cy="30%" r="70%">
            <stop offset="0%" stop-color="#ffffff" />
            <stop offset="70%" stop-color="#e8eff8" />
            <stop offset="100%" stop-color="#ced8e7" />
          </radialGradient>

          <radialGradient id="mimoSpecGrad" cx="50%" cy="50%" r="50%">
            <stop offset="0%" stop-color="rgba(255,255,255,0.95)" />
            <stop offset="100%" stop-color="rgba(255,255,255,0)" />
          </radialGradient>

          <linearGradient id="mimoRimGrad" x1="0%" y1="0%" x2="0%" y2="100%">
            <stop offset="0%" stop-color="rgba(255,255,255,0.8)" />
            <stop offset="100%" stop-color="rgba(180,198,224,0.25)" />
          </linearGradient>

          <radialGradient id="mimoEyeGrad" cx="42%" cy="36%" r="65%">
            <stop offset="0%" stop-color="#293145" />
            <stop offset="65%" stop-color="#141824" />
            <stop offset="100%" stop-color="#0b0e16" />
          </radialGradient>
        </defs>

        <!-- State aura ring (visible during listening/thinking/happy/error) -->
        <path
          class="mimo-aura"
          d="M 60 13
             C 93 13, 108 34, 108 62
             C 108 91, 90 107, 60 107
             C 30 107, 12 91, 12 62
             C 12 34, 27 13, 60 13 Z"
          fill="none"
          stroke="#3b82f6"
          stroke-width="2.5"
        />

        <ellipse cx="17" cy="63" rx="8.5" ry="13" fill="url(#mimoEarGrad)" />
        <ellipse cx="103" cy="63" rx="8.5" ry="13" fill="url(#mimoEarGrad)" />

        <path
          d="M 60 18
             C 89 18, 102 36, 102 62
             C 102 88, 86 102, 60 102
             C 34 102, 18 88, 18 62
             C 18 36, 31 18, 60 18 Z"
          fill="url(#mimoBodyGrad)"
          stroke="url(#mimoRimGrad)"
          stroke-width="1.2"
        />

        <ellipse
          cx="43"
          cy="34"
          rx="18"
          ry="9.5"
          transform="rotate(-22 43 34)"
          fill="url(#mimoSpecGrad)"
          opacity="0.85"
        />

        <g class="mimo-cheeks">
          <ellipse cx="34" cy="70" rx="6.5" ry="3.5" fill="#f7b2c4" />
          <ellipse cx="86" cy="70" rx="6.5" ry="3.5" fill="#f7b2c4" />
        </g>

        <g class="mimo-eye-group">
          <ellipse cx="43.5" cy="60" rx="8.4" ry="11.6" fill="url(#mimoEyeGrad)" />
          <circle cx="40.6" cy="55.2" r="2.9" fill="#ffffff" opacity="0.96" />
          <circle cx="46.2" cy="64.0" r="1.3" fill="#ffffff" opacity="0.72" />
        </g>

        <g class="mimo-eye-group">
          <ellipse cx="76.5" cy="60" rx="8.4" ry="11.6" fill="url(#mimoEyeGrad)" />
          <circle cx="73.6" cy="55.2" r="2.9" fill="#ffffff" opacity="0.96" />
          <circle cx="79.2" cy="64.0" r="1.3" fill="#ffffff" opacity="0.72" />
        </g>

        <path
          class="mimo-smile"
          d="M 54 73.5 Q 60 78.5 66 73.5"
          fill="none"
          stroke="#49566e"
          stroke-width="2"
          stroke-linecap="round"
        />
      </svg>
    </div>
    <div class="mimo-mic-badge" aria-hidden="true" title="Microphone active"></div>
    <div class="mimo-ground-shadow"></div>
  `;

  container.appendChild(root);

  let pointerDown = false;
  let startX = 0;
  let startY = 0;
  let dragStarted = false;
  let blinkTimer = null;

  const DRAG_THRESHOLD_PX = 5;

  function scheduleBlink() {
    clearTimeout(blinkTimer);
    const delay = 3000 + Math.random() * 2800;
    blinkTimer = setTimeout(() => {
      root.dataset.blinking = "true";
      setTimeout(() => {
        root.dataset.blinking = "false";
        if (Math.random() < 0.22) {
          setTimeout(() => {
            root.dataset.blinking = "true";
            setTimeout(() => {
              root.dataset.blinking = "false";
              scheduleBlink();
            }, 110);
          }, 130);
        } else {
          scheduleBlink();
        }
      }, 115);
    }, delay);
  }

  scheduleBlink();

  root.addEventListener("pointerdown", (e) => {
    if (e.button !== 0) return;
    pointerDown = true;
    dragStarted = false;
    startX = e.clientX;
    startY = e.clientY;
  });

  root.addEventListener("pointermove", (e) => {
    if (!pointerDown || dragStarted) return;
    const dx = Math.abs(e.clientX - startX);
    const dy = Math.abs(e.clientY - startY);
    if (dx >= DRAG_THRESHOLD_PX || dy >= DRAG_THRESHOLD_PX) {
      dragStarted = true;
      pointerDown = false;
      onDragStart?.();
    }
  });

  root.addEventListener("pointerup", (e) => {
    if (e.button !== 0) return;
    const wasClick = pointerDown && !dragStarted;
    pointerDown = false;
    dragStarted = false;
    if (wasClick) {
      onToggleMenu?.();
    }
  });

  root.addEventListener("pointercancel", () => {
    pointerDown = false;
    dragStarted = false;
  });

  root.addEventListener("keydown", (e) => {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      onToggleMenu?.();
    }
  });

  return {
    setState(state) {
      root.dataset.state = state;
    },
    setMicIndicator(mode) {
      root.dataset.mic = mode; // "off" | "on" | "listening"
    },
    destroy() {
      clearTimeout(blinkTimer);
      root.remove();
    },
  };
}
