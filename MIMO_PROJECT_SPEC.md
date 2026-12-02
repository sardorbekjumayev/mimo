# MIMO — Your Little AI Companion

**Project Type:** Lightweight AI Desktop Companion  
**Project Name:** Mimo  
**Platform:** Linux (Ubuntu)  
**Architecture:** Rust + Tauri 2  
**Frontend:** HTML, CSS, JavaScript  
**Backend:** Rust  
**Database:** SQLite  
**AI Provider:** OpenAI API (initially)

---

# 1. Project Overview

Mimo is a small, intelligent, animated desktop AI companion that lives on the user's screen.

It is not just an ordinary chatbot. It is a personal desktop assistant with a cute 3D character, an interactive interface, voice activation, AI-powered conversations, and multiple independent functional modules.

Mimo should always be available on the desktop without consuming unnecessary system resources.

The main idea is to create a small virtual companion that feels alive and can interact with the user naturally.

When the laptop starts, Mimo automatically launches and stays on the desktop.

The user can activate Mimo in two ways:

1. Clicking on the Mimo character.
2. Saying "Hi, Mimo!" to activate it through voice recognition.

After activation, Mimo displays its main menu with different functional modules.

The application must be lightweight, modular, responsive, and optimized for Linux.

# 2. Main Goals

The primary goals of Mimo are:

- Create a cute and interactive desktop AI companion.
- Maintain very low RAM and CPU consumption.
- Support AI-powered conversations.
- Provide multiple independent functional modules.
- Support voice activation.
- Display media content in a floating window.
- Run automatically when Ubuntu starts.
- Keep the architecture modular and expandable.
- Work efficiently without running unnecessary background processes.

# 3. Visual Identity and Character Design

## 3.1 Character Appearance

Mimo must look like a small, soft, rounded 3D robot.

Its visual appearance is extremely important.

Design requirements:

- White body.
- Soft and rounded geometry.
- Minimalistic appearance.
- Large expressive black eyes.
- Small, cute proportions.
- Smooth animations.
- Subtle shadows and lighting.
- Friendly and calm personality.
- Premium 3D appearance.

The character should look like a small floating companion rather than a traditional robot.

Avoid:
- Mechanical robot designs.
- Sharp edges.
- Complicated body structures.
- Excessive decorations.
- Aggressive expressions.
- Unnecessary visual effects.

## 3.2 Desktop Position

Mimo should:

- Initially appear in the bottom-right corner.
- Stay above normal desktop windows when possible.
- Be draggable to another screen position.
- Remember its last position.
- Have a transparent background.
- Avoid displaying unnecessary window borders.
- Remain compact when inactive.

The user should be able to interact with Mimo without opening a traditional desktop application window.

## 3.3 Character States

Mimo should have different visual states.

| State | Description |
|---|---|
| Idle | Mimo stays on the desktop and occasionally blinks. |
| Active | Mimo becomes active after clicking or voice activation. |
| Listening | Mimo indicates that it is listening to the user. |
| Thinking | Mimo displays a thinking animation. |
| Working | Mimo indicates that a task is being executed. |
| Happy | Mimo displays a happy expression. |
| Error | Mimo displays a subtle error expression. |

Animations must be lightweight.

Avoid unnecessarily expensive 3D rendering or continuous GPU-intensive effects.

Prefer optimized animations and event-driven state changes.

# 4. Activation System

Mimo must support two activation methods.

## 4.1 Mouse Activation

When the user clicks on Mimo:

1. Mimo changes from Idle to Active.
2. Its animation changes.
3. The main menu appears next to the character.
4. The user can select a module.

Clicking outside the interface should close the menu without terminating Mimo.

## 4.2 Voice Activation

The user should be able to activate Mimo by saying:

"Hi, Mimo!"

Requirements:

- Support wake-word detection.
- Use a lightweight voice recognition solution.
- Avoid continuously sending microphone audio to an external AI API.
- Process wake-word detection locally if possible.
- Provide a microphone permission and activation setting.
- Allow the user to disable voice activation.
- Display a visual indication when the microphone is active.

Voice activation must be implemented as an optional module.

The application must not continuously consume unnecessary CPU resources when voice activation is disabled.

# 5. Main Interface

When Mimo is activated, a compact menu should appear.

Initial menu structure:

```text
             MIMO
      Your Little Companion

       [ Chat       ]
       [ Media      ]
       [ Memory     ]
       [ Tools      ]
       [ System     ]
       [ Settings   ]

       Status: Online
```

The menu should visually match the character.

Design principles:

- Minimalistic interface.
- Rounded cards.
- Smooth transitions.
- Soft shadows.
- Light background.
- Clean typography.
- Consistent spacing.
- Responsive layout.

The interface should not feel like a traditional administration dashboard.

It should feel like interacting with a small personal companion.

# 6. Functional Modules

Each module must be independent.

The architecture should allow adding new modules without rewriting the entire application.

## 6.1 AI Companion — Chat

This is the main conversational module.

Features:

- Text-based conversations.
- AI-generated responses.
- Natural conversational style.
- Loading and thinking indicators.
- Conversation history.
- Ability to start a new conversation.
- Error handling when the API is unavailable.

The AI should behave like a friendly personal companion rather than a formal customer support chatbot.

AI integration:

- Use OpenAI API initially.
- Keep API communication inside the Rust backend.
- Never expose API keys in frontend JavaScript.
- Store API credentials securely.
- Allow changing the API configuration.

The AI model must not run locally.

All AI inference should happen through the external API to reduce laptop resource consumption.

## 6.2 Media Module

This module allows the user to send YouTube and supported media links to Mimo.

Example:

The user sends:

https://www.youtube.com/watch?v=VIDEO_ID

Mimo should:

1. Recognize that the message contains a media link.
2. Identify the media source.
3. Display a media window.
4. Position the window near the edge of the screen.
5. Allow the user to close or resize the window.

Requirements:

- Support YouTube links through an embedded player where permitted.
- Support compatible web-based video sources.
- Use the system browser or embedded web content for unsupported sources.
- Do not attempt to bypass DRM, authentication, or website restrictions.
- Do not automatically download media.
- Allow the user to control playback.

The media player should be independent of the main Mimo interface.

When the player closes, unnecessary resources should be released.

## 6.3 Memory Module

This module stores information locally.

Initial requirements:

- Store conversation history.
- Store user-created notes.
- Store selected preferences.
- Retrieve previous conversations.
- Allow deleting stored information.

Use SQLite.

Memory should be designed carefully.

Do not automatically store sensitive information.

The user must have control over saved data.

## 6.4 Tools Module

This module is intended for future utilities.

The initial implementation should provide an expandable module structure.

New tools can be added later without changing the core architecture.

Every tool should have:

- A unique identifier.
- A name.
- A description.
- An activation method.
- Input validation.
- Error handling.
- A clear result.

The AI may recommend a tool based on the user's request, but execution of sensitive or potentially destructive operations must require user confirmation.

## 6.5 System Module

This module provides basic laptop information.

Potential functionality:

- CPU usage.
- RAM usage.
- Battery status.
- System uptime.
- Disk usage.
- Network status.

System monitoring must be event-driven or use reasonable polling intervals.

Do not continuously collect unnecessary system information.

## 6.6 Settings Module

The settings module should contain:

- AI API configuration.
- Voice activation toggle.
- Microphone configuration.
- Startup behavior.
- Character position.
- Animation preferences.
- Theme preferences.
- Memory management.
- Application information.

# 7. Technical Architecture

Use a modular architecture.

Recommended structure:

```text
mimo/
│
├── src-tauri/
│   ├── src/
│   │   ├── main.rs
│   │   ├── lib.rs
│   │   │
│   │   ├── core/
│   │   │   ├── mod.rs
│   │   │   ├── app_state.rs
│   │   │   ├── event_manager.rs
│   │   │   └── module_manager.rs
│   │   │
│   │   ├── ai/
│   │   │   ├── mod.rs
│   │   │   ├── client.rs
│   │   │   ├── conversation.rs
│   │   │   └── prompts.rs
│   │   │
│   │   ├── modules/
│   │   │   ├── mod.rs
│   │   │   ├── media/
│   │   │   ├── memory/
│   │   │   ├── tools/
│   │   │   └── system/
│   │   │
│   │   ├── voice/
│   │   │   ├── mod.rs
│   │   │   └── wake_word.rs
│   │   │
│   │   ├── database/
│   │   │   ├── mod.rs
│   │   │   └── sqlite.rs
│   │   │
│   │   ├── security/
│   │   │   ├── mod.rs
│   │   │   └── credentials.rs
│   │   │
│   │   └── commands/
│   │       ├── mod.rs
│   │       ├── ai_commands.rs
│   │       ├── media_commands.rs
│   │       └── system_commands.rs
│   │
│   ├── Cargo.toml
│   └── tauri.conf.json
│
├── src/
│   ├── assets/
│   │   ├── models/
│   │   ├── animations/
│   │   └── icons/
│   │
│   ├── components/
│   │   ├── MimoCharacter/
│   │   ├── MainMenu/
│   │   ├── Chat/
│   │   ├── Media/
│   │   ├── Memory/
│   │   ├── Tools/
│   │   └── Settings/
│   │
│   ├── styles/
│   ├── App.html
│   ├── App.css
│   └── main.js
│
├── config/
│
├── docs/
│
├── .gitignore
├── README.md
└── package.json
```

This is an initial proposed structure. Adjust it when implementation details require it.

Avoid creating empty files or unnecessary abstractions.

# 8. Technology Stack

## Backend

**Rust**

Responsibilities:

- Application lifecycle.
- AI API communication.
- Module management.
- Database operations.
- System information.
- Voice activation.
- Background processing.
- Secure configuration.

## Desktop Framework

**Tauri 2**

Responsibilities:

- Desktop window management.
- Transparent windows.
- Always-on-top behavior.
- Frontend/backend communication.
- Linux desktop integration.

Official documentation:

https://v2.tauri.app/

## Frontend

Use:

- HTML
- CSS
- JavaScript

Keep the frontend lightweight.

Avoid adding a large frontend framework unless there is a clear technical reason.

## Database

**SQLite**

Use SQLite for local data storage.

## AI

**OpenAI API**

All API requests must be made from the Rust backend.

Use asynchronous HTTP requests and proper error handling.

## Linux Integration

Use Linux-compatible startup integration.

Prefer a user-level systemd service or an appropriate desktop autostart mechanism.

The application should run under the logged-in user's desktop session.

Do not run the graphical application as a root service.

# 9. Performance Requirements

Performance is one of the most important requirements.

Mimo must be designed for low resource consumption.

Target objectives:

| Metric | Target |
|---|---|
| Idle RAM | Approximately 5–20 MB if achievable |
| Idle CPU | Near 0% |
| Background activity | Event-driven |
| Startup | Fast |
| AI processing | External API |
| Database | Lightweight SQLite |
| Idle animations | Optimized |
| Network requests | Only when necessary |

These are optimization goals, not guaranteed measurements.

Measure actual RAM and CPU usage during development.

Important optimization rules:

1. Avoid unnecessary background threads.
2. Avoid continuous polling.
3. Do not run AI models locally.
4. Load modules only when required.
5. Release resources when modules close.
6. Avoid unnecessary dependencies.
7. Avoid continuous expensive 3D rendering.
8. Use lightweight animations.
9. Avoid unnecessary network requests.
10. Do not keep unused media windows alive.

# 10. API Security

The OpenAI API key must never be exposed in frontend code.

Requirements:

- Store API credentials securely.
- Never commit secrets to Git.
- Use environment variables or an appropriate Linux secret storage mechanism.
- Never print API keys in logs.
- Handle authentication failures.
- Handle API rate limits.
- Handle network failures.

The user must be able to configure the API key without modifying the source code.

# 11. Application Lifecycle

Expected behavior:

```text
Ubuntu starts
     |
     v
Mimo launches
     |
     v
Initialize lightweight backend
     |
     v
Load character interface
     |
     v
Enter IDLE state
     |
     v
Wait for user interaction
     |
     +---------------------+
     |                     |
     v                     v
 Mouse click          Voice activation
     |                     |
     +----------+----------+
                |
                v
          ACTIVE state
                |
                v
           Show menu
                |
                v
        User selects module
                |
                v
         Execute function
                |
                v
          Return to IDLE
```

Closing the menu must not terminate the entire application.

Mimo should continue running until the user explicitly exits it or shuts down the system.

# 12. UI/UX Requirements

The application should feel modern and polished.

Visual references:

- Minimalistic 3D characters.
- Soft white surfaces.
- Rounded interfaces.
- Smooth micro-interactions.
- Floating desktop widgets.
- Friendly character expressions.

Avoid:

- Traditional chatbot dashboard layouts.
- Excessive gradients.
- Excessive animations.
- Large panels.
- Unnecessary buttons.

The character should remain the main visual focus.

# 13. Development Roadmap

Develop Mimo incrementally.

Do not implement everything at once.

## Phase 1 — Desktop Foundation

Implement:

- Rust + Tauri 2 project.
- Transparent desktop window.
- Small floating character.
- Always-on-top behavior.
- Draggable character.
- Idle animation.
- Click activation.

Deliverable: Mimo appears on the Ubuntu desktop and responds to mouse interaction.

## Phase 2 — Character and Interface

Implement:

- Final character design.
- Main menu.
- Active and Idle states.
- Basic animations.
- Module navigation.

Deliverable: A visually complete interactive Mimo interface.

## Phase 3 — AI Integration

Implement:

- OpenAI API client.
- Secure API configuration.
- Chat interface.
- AI responses.
- Thinking animation.
- Error handling.

Deliverable: Mimo can communicate with the user.

## Phase 4 — Media Module

Implement:

- YouTube URL recognition.
- Embedded media player.
- Floating media window.
- Window controls.
- Resource cleanup.

Deliverable: Mimo can display supported media links.

## Phase 5 — Memory

Implement:

- SQLite database.
- Conversation history.
- Notes.
- User preferences.
- Memory management.

Deliverable: Mimo can save and retrieve local information.

## Phase 6 — Voice Activation

Implement:

- Microphone permission.
- Local wake-word detection.
- "Hi, Mimo!" activation.
- Listening animation.
- Voice activation settings.

Deliverable: Mimo can be activated through voice.

## Phase 7 — System and Tools

Implement:

- Basic system monitoring.
- Tools module.
- Extensible module architecture.

Deliverable: Mimo can provide additional desktop utilities.

## Phase 8 — Optimization and Packaging

Implement:

- RAM profiling.
- CPU profiling.
- Startup integration.
- Error logging.
- Application packaging.
- Linux installation instructions.

Deliverable: A stable, optimized Linux desktop application.

# 14. Development Rules for AI Coding Assistant

When developing this project, follow these rules strictly:

1. Work incrementally.
2. Do not implement all modules at once.
3. Do not create unnecessary abstractions.
4. Keep the architecture modular.
5. Prioritize low RAM consumption.
6. Prioritize low CPU consumption.
7. Keep the character visually consistent.
8. Use Rust for backend operations.
9. Keep API keys secure.
10. Test every major feature.
11. Explain important architectural decisions.
12. Do not introduce unnecessary dependencies.
13. Ensure compatibility with Ubuntu Linux.
14. Do not claim performance targets have been achieved without measuring them.

Before implementing each phase:

- Explain what will be implemented.
- Identify required dependencies.
- Explain potential resource costs.
- Implement the feature.
- Test it.
- Report the result.

If a proposed library significantly increases resource consumption, evaluate lighter alternatives.

# 15. Final Vision

Mimo should feel like a tiny digital creature living on the user's laptop.

It is always nearby, but never intrusive.

It should be visually charming, technically efficient, and useful in everyday computer usage.

The most important principle:

**Mimo should feel alive without consuming the resources of a heavy desktop application.**

The project should remain expandable so that new features and modules can be added in the future.

---

# Initial Development Instruction

Start with Phase 1 only.

Do not implement AI, voice recognition, media playback, or database functionality yet.

First, create the smallest possible working Tauri 2 + Rust desktop application for Ubuntu.

Focus exclusively on:

1. Creating the floating transparent window.
2. Displaying the Mimo character.
3. Implementing the white, rounded, 3D-inspired visual appearance.
4. Adding large expressive eyes.
5. Implementing lightweight idle animations.
6. Making the character draggable.
7. Opening and closing a small menu when clicked.
8. Measuring actual RAM and CPU consumption.

The first milestone is simple:

**I want to see Mimo living on my Ubuntu desktop.**

Only after this milestone works correctly should development continue to Phase 2.