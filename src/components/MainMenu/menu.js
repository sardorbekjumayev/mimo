const MENU_MODULES = [
  { id: "chat", label: "Chat", phase: "Phase 3" },
  { id: "media", label: "Media", phase: "Phase 4" },
  { id: "memory", label: "Memory", phase: "Phase 5" },
  { id: "tools", label: "Tools", phase: "Phase 7" },
  { id: "contacts", label: "Kontaktlar", phase: "Telegram" },
  { id: "settings", label: "Settings", phase: "Phase 2" },
];

const TTS_VOICES = [
  { id: "sevinch", label: "Sevinch" },
  { id: "jasur", label: "Jasur" },
  { id: "lola", label: "Lola" },
  { id: "kamola", label: "Kamola" },
  { id: "shoira", label: "Shoira" },
];

/**
 * Renders the compact Mimo main menu with UzbekVoice + Groq controls,
 * Dictation toggle, and Telegram confirmation/contacts UI.
 */
export function createMainMenu(
  container,
  {
    onSelectModule,
    onClose,
    onExit,
    onPushToTalk,
    onToggleHandsFree,
    onToggleDictation,
    onRunCommandOrSpeak,
    onConfirmTelegram,
    onCancelTelegram,
    onSaveContact,
    onDeleteContact,
  }
) {
  container.innerHTML = `
    <div class="menu-header">
      <div>
        <h1 class="menu-title">MIMO</h1>
        <p class="menu-subtitle">Your Little Companion</p>
      </div>
      <button class="menu-close-btn" type="button" aria-label="Close menu" title="Close">
        &times;
      </button>
    </div>

    <section class="voice-card" aria-label="Voice Assistant">
      <div class="voice-actions-row">
        <button class="voice-talk-btn" type="button" id="voice-talk-btn" data-active="false">
          <span>Gapirish</span>
        </button>
        <select class="voice-select" id="voice-model-select" aria-label="Ovoz turi">
          ${TTS_VOICES.map((v) => `<option value="${v.id}">${v.label}</option>`).join("")}
        </select>
      </div>

      <div class="voice-toggle-row">
        <span>"Hi, Mimo!" tinglash</span>
        <button class="voice-toggle-btn" type="button" id="hands-free-btn" data-enabled="false">
          O'chiq
        </button>
      </div>

      <div class="voice-toggle-row">
        <span>Kursor joyiga yozish</span>
        <button class="voice-toggle-btn" type="button" id="dictation-btn" data-enabled="false">
          O'chiq
        </button>
      </div>

      <form class="voice-input-row" id="voice-text-form">
        <input
          class="voice-text-input"
          id="voice-text-input"
          type="text"
          placeholder="Masalan: Telegramda Aliga salom yoz"
          autocomplete="off"
        />
        <button class="voice-send-btn" type="submit">Bajar</button>
      </form>

      <div class="voice-transcript" id="voice-transcript">
        Buyruq ayting yoki yozing.
      </div>
    </section>

    <section class="tg-confirm-card" id="tg-confirm-card" hidden>
      <div class="tg-confirm-title" id="tg-confirm-title">Telegram xabari</div>
      <input
        class="tg-confirm-input"
        id="tg-username-input"
        type="text"
        placeholder="@username yoki +99890..."
      />
      <input
        class="tg-confirm-input"
        id="tg-message-input"
        type="text"
        placeholder="Xabar matni"
      />
      <div class="tg-confirm-actions">
        <button class="tg-btn-primary" type="button" id="tg-send-btn">Yuborish</button>
        <button class="tg-btn-cancel" type="button" id="tg-cancel-btn">Bekor</button>
      </div>
    </section>

    <section class="contacts-card" id="contacts-card" hidden>
      <div class="tg-confirm-title">Telegram kontaktlar</div>
      <form class="voice-input-row" id="contact-add-form">
        <input class="tg-confirm-input" id="contact-name-input" type="text" placeholder="Ism (Ali)" />
        <input class="tg-confirm-input" id="contact-user-input" type="text" placeholder="@username" />
        <button class="voice-send-btn" type="submit">+</button>
      </form>
      <div class="contacts-list" id="contacts-list"></div>
    </section>

    <nav class="menu-items" aria-label="Modules">
      ${MENU_MODULES.map(
        (m) => `
          <button class="menu-item" type="button" data-module="${m.id}" title="${m.phase}">
            <span>${m.label}</span>
          </button>
        `
      ).join("")}
    </nav>

    <div class="menu-feedback" id="menu-feedback" aria-live="polite"></div>

    <footer class="menu-footer">
      <span class="status-pill">
        <span class="status-dot" aria-hidden="true"></span>
        <span id="status-label">Status: Online</span>
      </span>
      <button class="menu-exit-btn" type="button" id="menu-exit-btn">Exit</button>
    </footer>
  `;

  const feedbackEl = container.querySelector("#menu-feedback");
  const closeBtn = container.querySelector(".menu-close-btn");
  const exitBtn = container.querySelector("#menu-exit-btn");
  const talkBtn = container.querySelector("#voice-talk-btn");
  const handsFreeBtn = container.querySelector("#hands-free-btn");
  const dictationBtn = container.querySelector("#dictation-btn");
  const voiceSelect = container.querySelector("#voice-model-select");
  const textForm = container.querySelector("#voice-text-form");
  const textInput = container.querySelector("#voice-text-input");
  const transcriptEl = container.querySelector("#voice-transcript");
  const statusLabelEl = container.querySelector("#status-label");

  const tgCard = container.querySelector("#tg-confirm-card");
  const tgTitle = container.querySelector("#tg-confirm-title");
  const tgUserInput = container.querySelector("#tg-username-input");
  const tgMsgInput = container.querySelector("#tg-message-input");
  const tgSendBtn = container.querySelector("#tg-send-btn");
  const tgCancelBtn = container.querySelector("#tg-cancel-btn");

  const contactsCard = container.querySelector("#contacts-card");
  const contactAddForm = container.querySelector("#contact-add-form");
  const contactNameInput = container.querySelector("#contact-name-input");
  const contactUserInput = container.querySelector("#contact-user-input");
  const contactsListEl = container.querySelector("#contacts-list");

  let currentPendingTg = null;

  closeBtn.addEventListener("click", () => onClose?.());
  exitBtn.addEventListener("click", () => onExit?.());

  talkBtn.addEventListener("click", () => {
    onPushToTalk?.(voiceSelect.value);
  });

  handsFreeBtn.addEventListener("click", () => {
    const currentlyEnabled = handsFreeBtn.dataset.enabled === "true";
    onToggleHandsFree?.(!currentlyEnabled, voiceSelect.value);
  });

  dictationBtn.addEventListener("click", () => {
    const currentlyEnabled = dictationBtn.dataset.enabled === "true";
    onToggleDictation?.(!currentlyEnabled, voiceSelect.value);
  });

  textForm.addEventListener("submit", (e) => {
    e.preventDefault();
    const val = textInput.value.trim();
    if (!val) return;
    textInput.value = "";
    onRunCommandOrSpeak?.(val, voiceSelect.value);
  });

  tgSendBtn.addEventListener("click", () => {
    if (!currentPendingTg) return;
    const rawTarget = tgUserInput.value.trim();
    const isPhone = rawTarget.startsWith("+") || /^\d{7,}$/.test(rawTarget);
    onConfirmTelegram?.({
      recipient: currentPendingTg.recipient,
      username: isPhone ? null : rawTarget || currentPendingTg.resolvedUsername,
      phone: isPhone ? rawTarget : currentPendingTg.resolvedPhone,
      message: tgMsgInput.value.trim() || currentPendingTg.message,
      saveAlias: Boolean(rawTarget),
    });
  });

  tgCancelBtn.addEventListener("click", () => {
    onCancelTelegram?.();
  });

  contactAddForm.addEventListener("submit", (e) => {
    e.preventDefault();
    const name = contactNameInput.value.trim();
    const target = contactUserInput.value.trim();
    if (!name || !target) return;
    const isPhone = target.startsWith("+") || /^\d{7,}$/.test(target);
    onSaveContact?.({
      name,
      username: isPhone ? null : target,
      phone: isPhone ? target : null,
    });
    contactNameInput.value = "";
    contactUserInput.value = "";
  });

  container.querySelectorAll(".menu-item").forEach((btn) => {
    btn.addEventListener("click", () => {
      const moduleId = btn.dataset.module;
      const mod = MENU_MODULES.find((item) => item.id === moduleId);
      if (moduleId === "contacts") {
        contactsCard.hidden = !contactsCard.hidden;
        onSelectModule?.(mod);
        return;
      }
      if (mod) {
        feedbackEl.textContent = `${mod.label} arrives in ${mod.phase}.`;
        onSelectModule?.(mod);
      }
    });
  });

  return {
    setOpen(open) {
      container.setAttribute("aria-hidden", String(!open));
      if (!open) {
        feedbackEl.textContent = "";
      }
    },
    setHandsFree(enabled) {
      handsFreeBtn.dataset.enabled = String(Boolean(enabled));
      handsFreeBtn.textContent = enabled ? "Yoqiq" : "O'chiq";
    },
    setDictationMode(enabled) {
      dictationBtn.dataset.enabled = String(Boolean(enabled));
      dictationBtn.textContent = enabled ? "Yoqiq" : "O'chiq";
    },
    setPendingTelegram(pending) {
      currentPendingTg = pending;
      if (!pending) {
        tgCard.hidden = true;
        return;
      }
      contactsCard.hidden = true;
      tgCard.hidden = false;
      tgTitle.textContent = `Telegram -> ${pending.resolvedName || pending.recipient}`;
      tgUserInput.value = pending.resolvedUsername
        ? `@${pending.resolvedUsername}`
        : pending.resolvedPhone || "";
      tgMsgInput.value = pending.message || "";
    },
    renderContacts(contacts) {
      if (!contacts || contacts.length === 0) {
        contactsListEl.innerHTML = `<div style="font-size:10.5px;color:var(--text-secondary)">Hali kontakt yo'q.</div>`;
        return;
      }
      contactsListEl.innerHTML = contacts
        .map(
          (c) => `
          <div class="contact-chip">
            <span>${c.name} (${c.username ? `@${c.username}` : c.phone || ""})</span>
            <button class="contact-del-btn" type="button" data-del="${c.name}" title="O'chirish">&times;</button>
          </div>
        `
        )
        .join("");
      contactsListEl.querySelectorAll(".contact-del-btn").forEach((b) => {
        b.addEventListener("click", () => onDeleteContact?.(b.dataset.del));
      });
    },
    setVoicePhase(phase, heard, reply) {
      const listening = phase === "listening";
      const thinking = phase === "thinking";
      talkBtn.dataset.active = String(listening);
      talkBtn.disabled = listening || thinking;
      talkBtn.textContent = listening
        ? "Eshitmoqda..."
        : thinking
          ? "O'ylamoqda..."
          : phase === "speaking"
            ? "Gapirmoqda..."
            : "Gapirish";

      statusLabelEl.textContent =
        phase === "listening"
          ? "Status: Listening"
          : phase === "thinking"
            ? "Status: Thinking"
            : phase === "speaking"
              ? "Status: Speaking"
              : "Status: Online";

      const lines = [];
      if (heard) lines.push(`Siz: ${heard}`);
      if (reply) lines.push(`Mimo: ${reply}`);
      if (lines.length > 0) {
        transcriptEl.textContent = lines.join("\n");
      }
    },
    setFeedback(text) {
      feedbackEl.textContent = text || "";
    },
  };
}
