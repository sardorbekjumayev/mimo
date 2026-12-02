import { createMimoCharacter } from "./components/MimoCharacter/character.js";
import { createMainMenu } from "./components/MainMenu/menu.js";

const tauriInvoke = window.__TAURI__?.core?.invoke;
const tauriListen = window.__TAURI__?.event?.listen;

async function invoke(cmd, args = {}) {
  if (!tauriInvoke) {
    return null;
  }
  return tauriInvoke(cmd, args);
}

const stageEl = document.getElementById("mimo-stage");
const menuEl = document.getElementById("main-menu");
const characterSlotEl = document.getElementById("character-slot");

let isMenuOpen = false;
let happyResetTimer = null;
let handsFreeEnabled = false;
let hasPendingTelegram = false;
let hasPendingAgent = false;
let agentWorking = false;

function applyLayout(layout) {
  if (!layout) return;
  isMenuOpen = Boolean(layout.expanded);
  stageEl.dataset.expanded = String(isMenuOpen);
  stageEl.classList.toggle("anchor-left", layout.side === "left");
  stageEl.classList.toggle("anchor-right", layout.side === "right");
  stageEl.classList.toggle("anchor-top", layout.vertical === "top");
  stageEl.classList.toggle("anchor-bottom", layout.vertical === "bottom");

  character.setState(layout.characterState || (isMenuOpen ? "active" : "idle"));
  menu.setOpen(isMenuOpen);
}

async function setMenuExpanded(expanded) {
  if (isMenuOpen === expanded) return;
  const layout = await invoke("set_menu_expanded", { expanded });
  if (layout) {
    applyLayout(layout);
  } else {
    isMenuOpen = expanded;
    stageEl.dataset.expanded = String(expanded);
    character.setState(expanded ? "active" : "idle");
    menu.setOpen(expanded);
  }
}

const character = createMimoCharacter(characterSlotEl, {
  onToggleMenu: () => {
    // While Mimo is carrying out a screen task, clicking it is the emergency stop.
    if (agentWorking) {
      invoke("stop_agent");
      return;
    }
    setMenuExpanded(!isMenuOpen);
  },
  onDragStart: async () => {
    await invoke("start_drag");
    setTimeout(() => {
      invoke("save_window_position");
    }, 350);
  },
});

const menu = createMainMenu(menuEl, {
  onSelectModule: async (mod) => {
    if (mod?.id === "contacts") {
      const contacts = await invoke("get_telegram_contacts");
      menu.renderContacts(contacts || []);
    }
    clearTimeout(happyResetTimer);
    character.setState("happy");
    happyResetTimer = setTimeout(() => {
      if (isMenuOpen) {
        character.setState("active");
      }
    }, 650);
  },
  onClose: () => {
    setMenuExpanded(false);
  },
  onExit: () => {
    invoke("exit_app");
  },
  onPushToTalk: async (ttsModel) => {
    try {
      await invoke("listen_and_act", { ttsModel });
    } catch (err) {
      menu.setVoicePhase("error", null, String(err));
      character.setState("error");
      setTimeout(() => {
        character.setState(isMenuOpen ? "active" : "idle");
        menu.setVoicePhase("idle", null, null);
      }, 1600);
    }
  },
  onToggleHandsFree: async (enabled, ttsModel) => {
    try {
      const actual = await invoke("set_hands_free_listening", { enabled, ttsModel });
      handsFreeEnabled = Boolean(actual);
      menu.setHandsFree(handsFreeEnabled);
      character.setMicIndicator(handsFreeEnabled ? "on" : "off");
    } catch (err) {
      menu.setFeedback(String(err));
    }
  },
  onToggleDictation: async (enabled, ttsModel) => {
    try {
      const actual = await invoke("set_dictation_mode", { enabled, ttsModel });
      menu.setDictationMode(Boolean(actual));
      if (actual) {
        const status = await invoke("get_voice_status");
        if (status) {
          handsFreeEnabled = Boolean(status.handsFree);
          menu.setHandsFree(handsFreeEnabled);
          character.setMicIndicator(handsFreeEnabled ? "on" : "off");
        }
      }
    } catch (err) {
      menu.setFeedback(String(err));
    }
  },
  onRunCommandOrSpeak: async (commandText, ttsModel) => {
    try {
      await invoke("run_text_command", {
        commandText,
        speakReply: true,
        ttsModel,
      });
    } catch (err) {
      menu.setFeedback(String(err));
    }
  },
  onConfirmTelegram: async (payload) => {
    try {
      const msg = await invoke("confirm_telegram_send", payload);
      hasPendingTelegram = false;
      menu.setPendingTelegram(null);
      menu.setFeedback(msg || "Yuborildi");
      const contacts = await invoke("get_telegram_contacts");
      menu.renderContacts(contacts || []);
    } catch (err) {
      menu.setFeedback(String(err));
    }
  },
  onCancelTelegram: async () => {
    await invoke("cancel_telegram_send");
    hasPendingTelegram = false;
    menu.setPendingTelegram(null);
    menu.setFeedback("Bekor qilindi");
  },
  onSaveContact: async (entry) => {
    try {
      const updated = await invoke("save_telegram_contact", entry);
      menu.renderContacts(updated || []);
      menu.setFeedback("Kontakt saqlandi");
    } catch (err) {
      menu.setFeedback(String(err));
    }
  },
  onDeleteContact: async (name) => {
    const updated = await invoke("delete_telegram_contact", { name });
    menu.renderContacts(updated || []);
  },
  onOpenSettings: refreshSettings,
  onStopAgent: () => invoke("stop_agent"),
  onAnswerAgent: async (allow) => {
    hasPendingAgent = false;
    menu.setPendingAgent(null);
    await invoke("answer_agent_confirm", { allow });
  },
  onDiagnose: async () => {
    menu.setDiagnosing(true);
    try {
      menu.setDiagnostics(await invoke("diagnose_screen_control"));
    } catch (err) {
      menu.setSettingsNote(String(err), true);
    } finally {
      menu.setDiagnosing(false);
    }
  },
  onToggleScreenControl: async (enabled) => {
    try {
      const res = await invoke("set_screen_control", { enabled });
      menu.renderAgentSettings(res);
      menu.setSettingsNote(
        res?.screenControl ? "Ekranni boshqarish yoqildi" : "Ekranni boshqarish o'chirildi"
      );
    } catch (err) {
      menu.setSettingsNote(String(err), true);
    }
  },
  onSaveApiKey: async (kind, apiKey) => {
    menu.setKeyBusy(kind, true);
    menu.setSettingsNote("");
    try {
      const res = await invoke("save_api_key", { kind, apiKey });
      menu.clearKeyInput(kind);
      menu.renderApiKeys(res?.status);
      menu.setSettingsNote(res?.message || "Saqlandi", res?.verified === false);
      menu.setFeedback("");
    } catch (err) {
      menu.setSettingsNote(String(err), true);
    } finally {
      menu.setKeyBusy(kind, false);
      await refreshApiKeys();
    }
  },
  onClearApiKey: async (kind) => {
    try {
      const res = await invoke("clear_saved_api_key", { kind });
      menu.renderApiKeys(res?.status);
      menu.setSettingsNote(res?.message || "O'chirildi");
      if (kind === "uzbekvoice") {
        const status = await invoke("get_voice_status");
        handsFreeEnabled = Boolean(status?.handsFree);
        menu.setHandsFree(handsFreeEnabled);
        character.setMicIndicator(handsFreeEnabled ? "on" : "off");
      }
    } catch (err) {
      menu.setSettingsNote(String(err), true);
    }
  },
});

async function refreshApiKeys() {
  const status = await invoke("get_api_keys_status");
  if (status) menu.renderApiKeys(status);
}

async function refreshSettings() {
  await refreshApiKeys();
  const agent = await invoke("get_agent_settings");
  if (agent) menu.renderAgentSettings(agent);
}

if (tauriListen) {
  tauriListen("window://layout", (event) => {
    applyLayout(event.payload);
  });

  tauriListen("voice://status", (event) => {
    const p = event.payload;
    if (!p) return;
    handsFreeEnabled = Boolean(p.handsFree);
    agentWorking = p.phase === "working";
    menu.setHandsFree(handsFreeEnabled);
    menu.setDictationMode(Boolean(p.dictationMode));
    menu.setVoicePhase(p.phase, p.heard, p.reply);
    character.setState(p.characterState || (isMenuOpen ? "active" : "idle"));

    if (p.phase === "listening") {
      character.setMicIndicator("listening");
    } else if (handsFreeEnabled) {
      character.setMicIndicator("on");
    } else {
      character.setMicIndicator("off");
    }
  });

  tauriListen("agent://confirm", (event) => {
    const pending = event.payload || null;
    hasPendingAgent = Boolean(pending);
    menu.setPendingAgent(pending);
  });

  tauriListen("telegram://confirm", (event) => {
    const pending = event.payload || null;
    hasPendingTelegram = Boolean(pending);
    menu.setPendingTelegram(pending);
  });
}

(async function initVoiceState() {
  const status = await invoke("get_voice_status");
  if (!status) return;
  handsFreeEnabled = Boolean(status.handsFree);
  menu.setHandsFree(handsFreeEnabled);
  menu.setDictationMode(Boolean(status.dictationMode));
  character.setMicIndicator(handsFreeEnabled ? "on" : "off");
  if (!status.apiKeyConfigured) {
    menu.setFeedback("UzbekVoice kaliti yo'q. Settings → API kalitlari.");
  } else if (!status.groqKeyConfigured) {
    menu.setFeedback("Groq kaliti yo'q (oddiy rejim). Settings → API kalitlari.");
  }
  const contacts = await invoke("get_telegram_contacts");
  menu.renderContacts(contacts || []);
})();

stageEl.addEventListener("pointerdown", (e) => {
  if (!isMenuOpen) return;
  if (!menuEl.contains(e.target) && !characterSlotEl.contains(e.target)) {
    setMenuExpanded(false);
  }
});

window.addEventListener("blur", () => {
  // Keep the menu open while the user is typing/pasting an API key.
  if (isMenuOpen && !hasPendingTelegram && !hasPendingAgent && !menu.isSettingsOpen()) {
    setMenuExpanded(false);
  }
});

window.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && isMenuOpen) {
    setMenuExpanded(false);
  }
});
