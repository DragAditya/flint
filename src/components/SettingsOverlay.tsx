import { useEffect, useRef, useState } from "react";
import {
  Accessibility,
  RotateCcw,
  AppWindow,
  ArrowDownWideNarrow,
  Database,
  FolderTree,
  Gauge,
  Globe2,
  Info,
  Keyboard,
  Link2,
  Palette,
  Plus,
  Search,
  Trash2,
  X,
} from "lucide-react";
import clsx from "clsx";

import { call } from "../lib/api";
import { relativeTime } from "../lib/format";
import { setRecording, shortcutFromEvent, shortcutLabel } from "../lib/keys";
import type { Alias, Settings } from "../lib/types";
import { useApp } from "../store/app";
import { Keycap } from "./Keycap";
import { Logo } from "./Logo";
import { Field, Group, Note, Segmented, Slider, Toggle } from "./ui";

const SECTIONS = [
  { id: "general", label: "General", icon: AppWindow },
  { id: "appearance", label: "Appearance", icon: Palette },
  { id: "hotkey", label: "Hotkey", icon: Keyboard },
  { id: "search", label: "Search", icon: Search },
  { id: "indexing", label: "Indexing", icon: FolderTree },
  { id: "browser", label: "Browser", icon: Globe2 },
  { id: "ranking", label: "Ranking", icon: ArrowDownWideNarrow },
  { id: "providers", label: "Providers", icon: Gauge },
  { id: "shortcuts", label: "Shortcuts", icon: Accessibility },
  { id: "aliases", label: "Web aliases", icon: Link2 },
  { id: "data", label: "Data", icon: Database },
  { id: "about", label: "About", icon: Info },
] as const;

const ACCENTS = [
  { name: "Ice", value: "#7AA2FF" },
  { name: "Mint", value: "#6FD3A8" },
  { name: "Amber", value: "#E8B45F" },
  { name: "Coral", value: "#F0879A" },
  { name: "Violet", value: "#A78BFA" },
  { name: "Cyan", value: "#5FC9E8" },
];

const FOLDERS = [
  ["desktop", "Desktop"],
  ["documents", "Documents"],
  ["downloads", "Downloads"],
  ["pictures", "Pictures"],
  ["music", "Music"],
  ["videos", "Videos"],
];

const ENGINES = [
  { value: "google", label: "Google" },
  { value: "bing", label: "Bing" },
  { value: "duckduckgo", label: "DuckDuckGo" },
  { value: "brave", label: "Brave Search" },
  { value: "startpage", label: "Startpage" },
  { value: "youtube", label: "YouTube" },
  { value: "wikipedia", label: "Wikipedia" },
  { value: "github", label: "GitHub" },
];

export function SettingsOverlay() {
  const settings = useApp((state) => state.settings);
  const section = useApp((state) => state.settingsSection);
  const openSettings = useApp((state) => state.openSettings);
  const closeOverlay = useApp((state) => state.closeOverlay);
  const saveState = useApp((state) => state.saveState);
  const notify = useApp((state) => state.notify);
  const [confirmReset, setConfirmReset] = useState(false);

  if (!settings) return null;

  const resetEverything = () => {
    setConfirmReset(false);
    void call<{ settings: Settings; warning: string | null }>("reset_settings")
      .then((result) => {
        useApp.setState({ settings: result.settings });
        notify(
          result.warning ?? "Settings restored to defaults",
          result.warning ? "error" : "ok",
        );
      })
      .catch((error: unknown) => notify(String(error), "error"));
  };

  return (
    <div className="overlay" role="dialog" aria-label="Settings">
      <div className="overlay-head">
        <div>
          <div className="overlay-title">Settings</div>
          <div className="overlay-sub">stored locally · settings.json</div>
        </div>
        <div className="spacer" />
        <span className="save-state" data-state={saveState}>
          {saveState === "saving"
            ? "saving…"
            : saveState === "saved"
              ? "saved"
              : saveState === "error"
                ? "save failed"
                : ""}
        </span>
        {confirmReset ? (
          <span className="reset-confirm">
            <span>Reset all settings?</span>
            <button
              type="button"
              className="btn sm ghost"
              onClick={() => setConfirmReset(false)}
            >
              Cancel
            </button>
            <button type="button" className="btn sm danger" onClick={resetEverything}>
              Reset
            </button>
          </span>
        ) : (
          <button
            type="button"
            className="icon-btn"
            onClick={() => setConfirmReset(true)}
            title="Reset all settings to defaults"
            aria-label="Reset all settings"
          >
            <RotateCcw size={15} strokeWidth={1.8} />
          </button>
        )}
        <button
          type="button"
          className="icon-btn"
          onClick={closeOverlay}
          title="Close settings (Esc)"
          aria-label="Close settings"
        >
          <X size={15} strokeWidth={1.8} />
        </button>
      </div>
      <div className="settings-body">
        <nav className="settings-nav">
          {SECTIONS.map((item) => {
            const Icon = item.icon;
            return (
              <button
                key={item.id}
                type="button"
                className={clsx("nav-item", section === item.id && "active")}
                onClick={() => openSettings(item.id)}
              >
                <Icon size={14} strokeWidth={1.7} />
                {item.label}
              </button>
            );
          })}
        </nav>
        <div className="settings-content">
          <div className="settings-inner">
            {section === "general" ? <General settings={settings} /> : null}
            {section === "appearance" ? <Appearance settings={settings} /> : null}
            {section === "hotkey" ? <Hotkey settings={settings} /> : null}
            {section === "search" ? <SearchSettings settings={settings} /> : null}
            {section === "indexing" ? <Indexing settings={settings} /> : null}
            {section === "ranking" ? <Ranking settings={settings} /> : null}
            {section === "providers" ? <Providers settings={settings} /> : null}
            {section === "shortcuts" ? <Shortcuts settings={settings} /> : null}
            {section === "browser" ? <BrowserSection settings={settings} /> : null}
            {section === "aliases" ? <Aliases settings={settings} /> : null}
            {section === "data" ? <DataSection settings={settings} /> : null}
            {section === "about" ? <About /> : null}
          </div>
        </div>
      </div>
    </div>
  );
}

function useUpdate() {
  return useApp((state) => state.updateSettings);
}

function General({ settings }: { settings: Settings }) {
  const update = useUpdate();
  return (
    <>
      <div className="section-title">General</div>
      <div className="section-desc">
        Startup and window behavior. Flint stays out of the way until you call
        it.
      </div>
      <Group title="Startup">
        <Field
          name="Launch at login"
          description="Start Flint with Windows and stay in the tray."
        >
          <Toggle
            label="Launch at login"
            on={settings.launch_at_login}
            onChange={(value) => update({ launch_at_login: value })}
          />
        </Field>
        <Field
          name="Start hidden"
          description="Do not show the launcher until the hotkey is pressed."
        >
          <Toggle
            label="Start hidden"
            on={settings.start_hidden}
            onChange={(value) => update({ start_hidden: value })}
          />
        </Field>
        <Field
          name="Show tray icon"
          description="Tray menu with show, settings, rebuild, and quit."
        >
          <Toggle
            label="Show tray icon"
            on={settings.show_tray}
            onChange={(value) => update({ show_tray: value })}
          />
        </Field>
      </Group>
      <Group title="Window">
        <Field
          name="Hide when focus is lost"
          description="Clicking another window dismisses Flint."
        >
          <Toggle
            label="Hide when focus is lost"
            on={settings.hide_on_blur}
            onChange={(value) => update({ hide_on_blur: value })}
          />
        </Field>
        <Field
          name="Open animation"
          description="How the panel arrives and leaves. Bubble opens from a circle in the middle."
        >
          <Segmented
            label="Open animation"
            value={(settings.reveal as "bubble" | "rise" | "fade" | "none") ?? "bubble"}
            options={[
              { value: "bubble", label: "Bubble" },
              { value: "rise", label: "Rise" },
              { value: "fade", label: "Fade" },
              { value: "none", label: "None" },
            ]}
            onChange={(value) => update({ reveal: value })}
          />
        </Field>
        <Field
          name="Animation speed"
          description="How long the opening and closing shape takes."
        >
          <Slider
            label="Animation speed"
            value={settings.reveal_ms}
            min={80}
            max={500}
            step={10}
            format={(value) => `${value} ms`}
            onChange={(value) => update({ reveal_ms: value })}
          />
        </Field>
        <Field
          name="Window shadow"
          description="The soft glow that lifts the panel off the desktop. None removes it entirely."
        >
          <Segmented
            label="Window shadow"
            value={(settings.window_shadow as "soft" | "strong" | "none") ?? "soft"}
            options={[
              { value: "soft", label: "Soft" },
              { value: "strong", label: "Strong" },
              { value: "none", label: "None" },
            ]}
            onChange={(value) => update({ window_shadow: value })}
          />
        </Field>
        <Field
          name="Window position"
          description="Center on opening, near the top like Spotlight, or wherever you left it."
        >
          <Segmented
            label="Window position"
            value={
              (settings.window_position as "center" | "top" | "remember") ??
              "center"
            }
            options={[
              { value: "center", label: "Center" },
              { value: "top", label: "Top" },
              { value: "remember", label: "Remember" },
            ]}
            onChange={(value) => update({ window_position: value })}
          />
        </Field>
        <Field
          name="Close button behavior"
          description="Closing the launcher hides it. Quit from the tray menu."
          planned="Phase 2"
        >
          <Segmented
            label="Close behavior"
            value={settings.close_behavior as "hide" | "quit"}
            options={[
              { value: "hide", label: "Hide" },
              { value: "quit", label: "Quit" },
            ]}
            onChange={(value) => update({ close_behavior: value })}
            disabled
          />
        </Field>
      </Group>
    </>
  );
}

function Appearance({ settings }: { settings: Settings }) {
  const update = useUpdate();
  return (
    <>
      <div className="section-title">Appearance</div>
      <div className="section-desc">
        The launcher is an instrument. Keep chrome quiet and let results carry
        the color.
      </div>
      <Group title="Theme">
        <Field name="Mode" description="Dark graphite or a light paper panel.">
          <Segmented
            label="Theme"
            value={settings.theme as "dark" | "light"}
            options={[
              { value: "dark", label: "Dark" },
              { value: "light", label: "Light" },
            ]}
            onChange={(value) => update({ theme: value })}
          />
        </Field>
        <Field name="Accent" description="Selection, focus, and keycap highlights.">
          <div className="swatches">
            {ACCENTS.map((accent) => (
              <button
                key={accent.value}
                type="button"
                className={clsx(
                  "swatch",
                  settings.accent.toLowerCase() === accent.value.toLowerCase() &&
                    "active",
                )}
                style={{ ["--swatch" as string]: accent.value }}
                title={accent.name}
                aria-label={accent.name}
                onClick={() => update({ accent: accent.value })}
              />
            ))}
          </div>
        </Field>
        <Field name="Panel opacity" description="Lower values let the desktop through.">
          <Slider
            label="Panel opacity"
            value={settings.opacity}
            min={0.7}
            max={1}
            step={0.01}
            format={(value) => `${Math.round(value * 100)}%`}
            onChange={(value) => update({ opacity: value })}
          />
        </Field>
      </Group>
      <Group title="Layout">
        <Field name="Density" description="Row height for the result list.">
          <Segmented
            label="Density"
            value={settings.density as "compact" | "comfortable"}
            options={[
              { value: "compact", label: "Compact" },
              { value: "comfortable", label: "Comfortable" },
            ]}
            onChange={(value) => update({ density: value })}
          />
        </Field>
        <Field name="Font size" description="Base size for titles and labels.">
          <Slider
            label="Font size"
            value={settings.font_size}
            min={11}
            max={20}
            format={(value) => `${value}px`}
            onChange={(value) => update({ font_size: value })}
          />
        </Field>
        <Field name="Icon size" description="Result tile size.">
          <Slider
            label="Icon size"
            value={settings.icon_size}
            min={20}
            max={44}
            format={(value) => `${value}px`}
            onChange={(value) => update({ icon_size: value })}
          />
        </Field>
        <Field name="Corner radius" description="Outer panel rounding.">
          <Slider
            label="Corner radius"
            value={settings.corner_radius}
            min={0}
            max={24}
            format={(value) => `${value}px`}
            onChange={(value) => update({ corner_radius: value })}
          />
        </Field>
        <Field
          name="Show descriptions"
          description="Secondary line under each result."
        >
          <Toggle
            label="Show descriptions"
            on={settings.show_descriptions}
            onChange={(value) => update({ show_descriptions: value })}
          />
        </Field>
      </Group>
      <Group title="Motion">
        <Field
          name="Animation level"
          description="Full uses panel and list transitions; Off removes them."
        >
          <Segmented
            label="Animation level"
            value={settings.motion as "full" | "subtle" | "off"}
            options={[
              { value: "full", label: "Full" },
              { value: "subtle", label: "Subtle" },
              { value: "off", label: "Off" },
            ]}
            onChange={(value) => update({ motion: value })}
          />
        </Field>
      </Group>
    </>
  );
}

function ShortcutRecorder({
  value,
  onChange,
  label,
  disabled,
}: {
  value: string;
  onChange: (value: string) => void;
  label: string;
  disabled?: boolean;
}) {
  const [capturing, setCapturing] = useState(false);
  const ref = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    setRecording(capturing);
    if (!capturing) return;
    const handler = (event: KeyboardEvent) => {
      event.preventDefault();
      event.stopPropagation();
      if (event.key === "Escape") {
        setCapturing(false);
        return;
      }
      const combo = shortcutFromEvent(event, true);
      if (combo) {
        onChange(combo);
        setCapturing(false);
      }
    };
    window.addEventListener("keydown", handler, true);
    return () => {
      window.removeEventListener("keydown", handler, true);
      setRecording(false);
    };
  }, [capturing, onChange]);

  return (
    <button
      ref={ref}
      type="button"
      className="recorder"
      data-capturing={capturing}
      aria-label={`Record ${label}`}
      disabled={disabled}
      onClick={() => setCapturing((current) => !current)}
    >
      {capturing ? "Press keys…" : shortcutLabel(value) || "Not set"}
    </button>
  );
}

function Hotkey({ settings }: { settings: Settings }) {
  const update = useUpdate();
  return (
    <>
      <div className="section-title">Hotkey</div>
      <div className="section-desc">
        The global shortcut works from any app. Flint falls back to a free
        combination if yours is taken.
      </div>
      <Group title="Global">
        <Field
          name="Show / hide Flint"
          description="Requires at least one modifier. Applied as soon as you press it."
        >
          <ShortcutRecorder
            label="global hotkey"
            value={settings.hotkey}
            onChange={(value) => update({ hotkey: value })}
          />
        </Field>
      </Group>
      <Group title="Selected text">
        <Field
          name="Search the selection"
          description="Press this while text is selected in any app. Flint copies the selection, restores your clipboard, and opens with it."
        >
          <ShortcutRecorder
            label="selection hotkey"
            value={settings.selection_hotkey}
            onChange={(value) => update({ selection_hotkey: value })}
          />
        </Field>
      </Group>
      <Note>
        Default is <Keycap>Alt</Keycap> <Keycap>Space</Keycap> for the launcher
        and <Keycap>Ctrl</Keycap> <Keycap>Alt</Keycap> <Keycap>Space</Keycap>{" "}
        for the selection. If another app owns one, Flint reports the
        combination it actually registered and saves that.
      </Note>
    </>
  );
}

function SearchSettings({ settings }: { settings: Settings }) {
  const update = useUpdate();
  return (
    <>
      <div className="section-title">Search</div>
      <div className="section-desc">
        How the query is matched, how many results come back, and what happens
        when nothing local matches.
      </div>
      <Group title="Matching">
        <Field
          name="Result limit"
          description="Upper bound after ranking. Also caps the rendered list."
        >
          <Slider
            label="Result limit"
            value={settings.result_limit}
            min={10}
            max={100}
            step={5}
            onChange={(value) => update({ result_limit: value })}
          />
        </Field>
        <Field
          name="Typing debounce"
          description="Delay before a search runs while you type."
        >
          <Slider
            label="Typing debounce"
            value={settings.debounce_ms}
            min={0}
            max={300}
            step={10}
            format={(value) => `${value} ms`}
            onChange={(value) => update({ debounce_ms: value })}
          />
        </Field>
        <Field
          name="Fuzzy threshold"
          description="Higher is stricter. Below this, fuzzy and typo matches are dropped."
        >
          <Slider
            label="Fuzzy threshold"
            value={settings.fuzzy_threshold}
            min={0}
            max={1}
            step={0.05}
            format={(value) => value.toFixed(2)}
            onChange={(value) => update({ fuzzy_threshold: value })}
          />
        </Field>
        <Field
          name="Typo tolerance"
          description="Allow transposed or missing letters in titles."
        >
          <Toggle
            label="Typo tolerance"
            on={settings.typo_tolerance}
            onChange={(value) => update({ typo_tolerance: value })}
          />
        </Field>
        <Field
          name="Include hidden files"
          description="Index dotfiles and entries marked hidden. Rebuilds the index."
        >
          <Toggle
            label="Include hidden files"
            on={settings.show_hidden}
            onChange={(value) => update({ show_hidden: value })}
          />
        </Field>
      </Group>
      <Group title="Web fallback">
        <Field
          name="Offer a web search"
          description="When nothing local matches, show a row that opens your browser. Off keeps every query on this PC."
        >
          <Toggle
            label="Web fallback"
            on={settings.web_fallback}
            onChange={(value) => update({ web_fallback: value })}
          />
        </Field>
        <Field
          name="Search engine"
          description="Used by the fallback row and by the g, !g and site: shortcuts."
        >
          <select
            className="select"
            value={settings.search_engine}
            onChange={(event) => update({ search_engine: event.target.value })}
          >
            {ENGINES.map((engine) => (
              <option key={engine.value} value={engine.value}>
                {engine.label}
              </option>
            ))}
          </select>
        </Field>
        <Field
          name="Private mode"
          description="Stop recording usage, history, and adaptive ranking."
        >
          <Toggle
            label="Private mode"
            on={settings.private_mode}
            onChange={(value) => update({ private_mode: value })}
          />
        </Field>
      </Group>
      <OnlineSearch settings={settings} />
    </>
  );
}

function OnlineSearch({ settings }: { settings: Settings }) {
  const update = useUpdate();
  return (
    <Group title="Online answers">
      <Field
        name="Online answers"
        description="Weather, currency, IP, translate, and search suggestions call a public API. Off means Flint makes no network requests at all."
      >
        <Toggle
          label="Online answers"
          on={settings.online_answers}
          onChange={(value) => update({ online_answers: value })}
        />
      </Field>
      <Field
        name="Search suggestions"
        description="Google's completion list, shown above your results. Requires online answers."
      >
        <Toggle
          label="Search suggestions"
          on={settings.search_suggestions}
          onChange={(value) => update({ search_suggestions: value })}
        />
      </Field>
      <Note>
        Providers used: Open-Meteo (weather), Frankfurter (currency), ipify (IP),
        Google (suggestions, translate). No keys, no accounts, nothing stored on
        a server.
      </Note>
    </Group>
  );
}

function Indexing({ settings }: { settings: Settings }) {
  const update = useUpdate();
  const status = useApp((state) => state.status);
  const rebuild = useApp((state) => state.rebuildIndex);
  const notify = useApp((state) => state.notify);
  const [newFolder, setNewFolder] = useState("");

  const toggleFolder = (name: string) => {
    const active = settings.indexed_folders.some(
      (folder) => folder.toLowerCase() === name,
    );
    update({
      indexed_folders: active
        ? settings.indexed_folders.filter(
            (folder) => folder.toLowerCase() !== name,
          )
        : [...settings.indexed_folders, name],
    });
  };

  const addExclusion = () => {
    const value = newFolder.trim();
    if (!value) return;
    if (
      settings.exclusions.some(
        (entry) => entry.toLowerCase() === value.toLowerCase(),
      )
    ) {
      setNewFolder("");
      return;
    }
    update({ exclusions: [...settings.exclusions, value] });
    setNewFolder("");
  };

  return (
    <>
      <div className="section-title">Indexing</div>
      <div className="section-desc">
        Flint indexes the Start Menu, known folders, and built-in commands. No
        network calls, no telemetry.
      </div>
      <Group title="Sources">
        <Field
          name="Index files and folders"
          description="When off, only apps and commands are searchable."
        >
          <Toggle
            label="Index files and folders"
            on={settings.file_index_enabled}
            onChange={(value) => update({ file_index_enabled: value })}
          />
        </Field>
        <Field
          name="Known folders"
          description="Desktop, Documents, Downloads, and media libraries."
        >
          <div className="check-grid">
            {FOLDERS.map(([value, label]) => (
              <label key={value} className="check">
                <input
                  type="checkbox"
                  checked={settings.indexed_folders.some(
                    (folder) => folder.toLowerCase() === value,
                  )}
                  onChange={() => toggleFolder(value)}
                  disabled={!settings.file_index_enabled}
                />
                {label}
              </label>
            ))}
          </div>
        </Field>
        <Field
          name="Maximum depth"
          description="How deep to walk each folder. 6 keeps indexing fast."
        >
          <Slider
            label="Maximum depth"
            value={settings.max_depth}
            min={1}
            max={12}
            onChange={(value) => update({ max_depth: value })}
          />
        </Field>
      </Group>
      <Group title="Exclusions">
        <Field
          name="Skip these names"
          description="Folder or file names, case-insensitive. Changing this rebuilds the index."
        >
          <div className="chips">
            {settings.exclusions.map((entry) => (
              <span key={entry} className="chip">
                {entry}
                <button
                  type="button"
                  title={`Remove ${entry}`}
                  aria-label={`Remove ${entry}`}
                  onClick={() =>
                    update({
                      exclusions: settings.exclusions.filter(
                        (item) => item !== entry,
                      ),
                    })
                  }
                >
                  <X size={10} strokeWidth={2.2} />
                </button>
              </span>
            ))}
          </div>
        </Field>
        <div className="chip-add">
          <input
            className="text-input sans"
            placeholder="e.g. node_modules"
            value={newFolder}
            onChange={(event) => setNewFolder(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") {
                event.preventDefault();
                addExclusion();
              }
            }}
          />
          <button type="button" className="btn sm" onClick={addExclusion}>
            <Plus size={12} strokeWidth={2} />
            Add
          </button>
        </div>
      </Group>
      <Group title="Index health">
        <Field
          name="Current index"
          description={
            status
              ? `${status.count.toLocaleString()} items · ${
                  status.last_indexed
                    ? `built ${relativeTime(status.last_indexed)}`
                    : "not built yet"
                }${status.indexing ? " · rebuilding now" : ""}`
              : "Loading status…"
          }
        >
          <button
            type="button"
            className="btn"
            onClick={() => void rebuild()}
            disabled={status?.indexing}
          >
            Rebuild now
          </button>
        </Field>
        {status?.folders.length ? (
          <Field
            name="Folders scanned"
            description={status.folders.join(" · ")}
          >
            <span />
          </Field>
        ) : null}
        {status?.errors.length ? (
          <Field name="Warnings" description={status.errors.join(" · ")}>
            <button
              type="button"
              className="btn sm ghost"
              onClick={() => void notify(status.errors[0], "error")}
            >
              Show
            </button>
          </Field>
        ) : null}
      </Group>
    </>
  );
}

function Ranking({ settings }: { settings: Settings }) {
  const update = useUpdate();
  const resetUsage = useApp((state) => state.resetUsage);
  const [confirmReset, setConfirmReset] = useState(false);

  const patch = (next: Partial<Settings["ranking"]>) =>
    update({ ranking: { ...settings.ranking, ...next } });

  return (
    <>
      <div className="section-title">Ranking</div>
      <div className="section-desc">
        Frequency and recency are learned locally from what you open. These
        weights change how strongly they influence the order.
      </div>
      <Group title="Learning">
        <Field
          name="Adaptive ranking"
          description="Boost items you open often and recently."
        >
          <Toggle
            label="Adaptive ranking"
            on={settings.ranking.learning_enabled}
            onChange={(value) => patch({ learning_enabled: value })}
          />
        </Field>
        <Field
          name="Frequency weight"
          description="Multiplier on the logarithmic open-count boost."
        >
          <Slider
            label="Frequency weight"
            value={settings.ranking.frequency_weight}
            min={0}
            max={3}
            step={0.1}
            format={(value) => `${value.toFixed(1)}×`}
            onChange={(value) => patch({ frequency_weight: value })}
            disabled={!settings.ranking.learning_enabled}
          />
        </Field>
        <Field
          name="Recency weight"
          description="Multiplier on the exponential decay boost."
        >
          <Slider
            label="Recency weight"
            value={settings.ranking.recency_weight}
            min={0}
            max={3}
            step={0.1}
            format={(value) => `${value.toFixed(1)}×`}
            onChange={(value) => patch({ recency_weight: value })}
            disabled={!settings.ranking.learning_enabled}
          />
        </Field>
        <Field
          name="Half-life"
          description="Days until a recency boost halves."
        >
          <Slider
            label="Half-life"
            value={settings.ranking.half_life_days}
            min={1}
            max={180}
            format={(value) => `${value} d`}
            onChange={(value) => patch({ half_life_days: value })}
            disabled={!settings.ranking.learning_enabled}
          />
        </Field>
      </Group>
      <Group title="Overrides">
        <Field
          name="Pinned boost"
          description="Points added to items you pin from the action panel."
        >
          <Slider
            label="Pinned boost"
            value={settings.ranking.pin_boost}
            min={0}
            max={1000}
            step={50}
            onChange={(value) => patch({ pin_boost: value })}
          />
        </Field>
        <Field
          name="Category boost"
          description="Small preference for apps and commands over files."
        >
          <Toggle
            label="Category boost"
            on={settings.ranking.category_boost}
            onChange={(value) => patch({ category_boost: value })}
          />
        </Field>
      </Group>
      <Group title="Reset">
        <Field
          name="Usage data"
          description="Clears open counts and pins. History stays unless cleared separately."
        >
          {confirmReset ? (
            <div style={{ display: "flex", gap: 6 }}>
              <button
                type="button"
                className="btn sm ghost"
                onClick={() => setConfirmReset(false)}
              >
                Cancel
              </button>
              <button
                type="button"
                className="btn sm danger"
                onClick={() => {
                  setConfirmReset(false);
                  void resetUsage();
                }}
              >
                Reset usage
              </button>
            </div>
          ) : (
            <button
              type="button"
              className="btn"
              onClick={() => setConfirmReset(true)}
            >
              Reset usage
            </button>
          )}
        </Field>
      </Group>
    </>
  );
}

function Providers({ settings }: { settings: Settings }) {
  const update = useUpdate();
  const patch = (next: Partial<Settings["providers"]>) =>
    update({ providers: { ...settings.providers, ...next } });

  const rows: Array<{
    key: keyof Settings["providers"];
    weightKey: keyof Settings["providers"];
    name: string;
    description: string;
  }> = [
    {
      key: "apps",
      weightKey: "apps_weight",
      name: "Applications",
      description: "Start Menu shortcuts and installed apps.",
    },
    {
      key: "files",
      weightKey: "files_weight",
      name: "Files & folders",
      description: "Indexed known folders, respecting exclusions.",
    },
    {
      key: "commands",
      weightKey: "commands_weight",
      name: "Commands",
      description: "Settings, Task Manager, power, and shell actions.",
    },
    {
      key: "web",
      weightKey: "web_weight",
      name: "Web",
      description: "Alias results and the no-match search fallback.",
    },
    {
      key: "calculator",
      weightKey: "calculator_weight",
      name: "Calculator",
      description: "Inline arithmetic such as 24 * 7 + 3.",
    },
    {
      key: "browser",
      weightKey: "browser_weight",
      name: "Browser history",
      description: "Pages and bookmarks from installed browsers.",
    },
  ];

  return (
    <>
      <div className="section-title">Providers</div>
      <div className="section-desc">
        Enable a provider to include it in search, then tune how much its scores
        count.
      </div>
      {rows.map((row) => (
        <Group key={row.key} title={row.name}>
          <Field name={`Search ${row.name.toLowerCase()}`} description={row.description}>
            <Toggle
              label={`Enable ${row.name}`}
              on={Boolean(settings.providers[row.key])}
              onChange={(value) => patch({ [row.key]: value })}
            />
          </Field>
          <Field
            name="Weight"
            description="0.1× to 3×. Applied before usage boosts."
          >
            <Slider
              label={`${row.name} weight`}
              value={Number(settings.providers[row.weightKey])}
              min={0.1}
              max={3}
              step={0.1}
              format={(value) => `${value.toFixed(1)}×`}
              onChange={(value) => patch({ [row.weightKey]: value })}
              disabled={!settings.providers[row.key]}
            />
          </Field>
        </Group>
      ))}
    </>
  );
}

function BrowserSection({ settings }: { settings: Settings }) {
  const update = useUpdate();
  const [detected, setDetected] = useState<string[] | null>(null);

  useEffect(() => {
    let alive = true;
    void call<string[]>("detected_browsers")
      .then((names) => {
        if (alive) setDetected(names);
      })
      .catch(() => {
        if (alive) setDetected([]);
      });
    return () => {
      alive = false;
    };
  }, []);

  return (
    <>
      <div className="section-title">Browser</div>
      <div className="section-desc">
        Search the pages you visited and the sites you bookmarked, without
        opening the browser first. Flint works on a throwaway copy of each
        database, so the browser can stay open.
      </div>

      <Group title="Sources">
        <Field
          name="History"
          description="Visited pages, ranked by visits and recency."
        >
          <Toggle
            label="Read browser history"
            on={settings.browser_history}
            onChange={(value) => update({ browser_history: value })}
          />
        </Field>
        <Field
          name="History scope"
          description="Sites only keeps one row per website. A video watched on YouTube counts as a YouTube visit, without listing the video."
        >
          <Segmented
            label="History scope"
            value={settings.browser_history_scope ?? "sites"}
            options={[
              { value: "sites", label: "Sites" },
              { value: "pages", label: "Pages" },
            ]}
            onChange={(value) => update({ browser_history_scope: value })}
          />
        </Field>
        <Field
          name="Bookmarks"
          description="Saved pages from the same profiles."
        >
          <Toggle
            label="Read browser bookmarks"
            on={settings.browser_bookmarks}
            onChange={(value) => update({ browser_bookmarks: value })}
          />
        </Field>
      </Group>

      <Group title="Coverage">
        <Field
          name="Entries per profile"
          description="Newest entries first. Higher values use more memory."
        >
          <Slider
            label="Browser entries"
            value={settings.browser_max_entries}
            min={500}
            max={50_000}
            step={500}
            format={(value) => value.toLocaleString("en-US")}
            onChange={(value) => update({ browser_max_entries: value })}
          />
        </Field>
      </Group>

      <Group title="Detected browsers">
        {detected === null ? (
          <div className="note">Checking profiles…</div>
        ) : detected.length === 0 ? (
          <div className="note">
            No supported browsers found. Flint reads Chrome, Chrome Beta, Brave,
            Edge, Vivaldi, Chromium, Opera, and Firefox.
          </div>
        ) : (
          <div className="browser-list">
            {detected.map((name) => (
              <div key={name} className="browser-chip">
                <Globe2 size={13} strokeWidth={1.8} />
                {name}
              </div>
            ))}
          </div>
        )}
      </Group>

      <Note>
        Only history and bookmark URLs are read. Cookies, passwords, form data,
        and page content are never touched, and Flint never writes to a profile.
        The list refreshes when the launcher opens and a database changed.
      </Note>
    </>
  );
}

function Shortcuts({ settings }: { settings: Settings }) {
  const update = useUpdate();
  const patch = (next: Partial<Settings["shortcuts"]>) =>
    update({ shortcuts: { ...settings.shortcuts, ...next } });

  const rows: Array<{ key: keyof Settings["shortcuts"]; name: string; desc: string }> = [
    { key: "next", name: "Next result", desc: "Move the selection down." },
    { key: "prev", name: "Previous result", desc: "Move the selection up." },
    { key: "actions", name: "Action panel", desc: "Open or close contextual actions." },
    { key: "close", name: "Dismiss", desc: "Close actions, then overlays, then the launcher." },
    { key: "settings", name: "Settings", desc: "Open this overlay." },
    { key: "history", name: "History", desc: "Open recent searches." },
    { key: "copy_path", name: "Copy path", desc: "Copy the selected item's path." },
    { key: "reveal", name: "Reveal", desc: "Show the selected item in Explorer." },
  ];

  return (
    <>
      <div className="section-title">Shortcuts</div>
      <div className="section-desc">
        In-app keys. Click a field, press a combination with a modifier, and
        press Esc to cancel recording.
      </div>
      <Group title="Navigation">
        {rows.map((row) => (
          <Field key={row.key} name={row.name} description={row.desc}>
            <ShortcutRecorder
              label={row.name}
              value={settings.shortcuts[row.key]}
              onChange={(value) => patch({ [row.key]: value })}
            />
          </Field>
        ))}
      </Group>
      <Note>
        The global show/hide key lives in the Hotkey section. Arrow keys and
        Enter always work even if you remap the fields above.
      </Note>
    </>
  );
}

function Aliases({ settings }: { settings: Settings }) {
  const update = useUpdate();
  const [filter, setFilter] = useState("");

  const patch = (index: number, next: Partial<Alias>) => {
    const aliases = settings.aliases.map((alias, i) =>
      i === index ? { ...alias, ...next } : alias,
    );
    update({ aliases });
  };

  const remove = (index: number) => {
    update({ aliases: settings.aliases.filter((_, i) => i !== index) });
  };

  const add = () => {
    update({
      aliases: [
        ...settings.aliases,
        { keyword: "", name: "", url_template: "", enabled: true },
      ],
    });
  };

  return (
    <>
      <div className="section-title">Web aliases</div>
      <div className="section-desc">
        Type a keyword, then a query: <code>g rust ownership</code>. The URL
        must contain <code>{"{query}"}</code> or <code>%s</code>.
      </div>
      <div className="alias-filter">
        <Search size={13} strokeWidth={1.8} />
        <input
          className="text-input sans"
          placeholder="Filter by keyword or site"
          value={filter}
          aria-label="Filter aliases"
          onChange={(event) => setFilter(event.target.value)}
        />
      </div>
      <Group
        title={
          filter.trim()
            ? `${settings.aliases.filter((alias) => {
                const needle = filter.trim().toLowerCase();
                return (
                  alias.keyword.toLowerCase().includes(needle) ||
                  alias.name.toLowerCase().includes(needle)
                );
              }).length} of ${settings.aliases.length} aliases`
            : `${settings.aliases.length} aliases`
        }
      >
        <div className="alias-list">
          {settings.aliases
            .map((alias, index) => ({ alias, index }))
            .filter(({ alias }) => {
              const needle = filter.trim().toLowerCase();
              if (!needle) return true;
              return (
                alias.keyword.toLowerCase().includes(needle) ||
                alias.name.toLowerCase().includes(needle)
              );
            })
            .map(({ alias, index }) => (
            <div
              key={index}
              className={clsx("alias-card", !alias.enabled && "alias-off")}
            >
              <div className="alias-top">
                <input
                  className="text-input alias-keyword"
                  placeholder="key"
                  value={alias.keyword}
                  aria-label="Alias keyword"
                  onChange={(event) =>
                    patch(index, { keyword: event.target.value.trim() })
                  }
                />
                <input
                  className="text-input sans alias-name"
                  placeholder="Name"
                  value={alias.name}
                  aria-label="Alias name"
                  onChange={(event) => patch(index, { name: event.target.value })}
                />
                <Toggle
                  label={`Enable ${alias.name || alias.keyword || "alias"}`}
                  on={alias.enabled}
                  onChange={(value) => patch(index, { enabled: value })}
                />
                <button
                  type="button"
                  className="icon-btn"
                  title="Delete alias"
                  aria-label="Delete alias"
                  onClick={() => remove(index)}
                >
                  <Trash2 size={13} strokeWidth={1.8} />
                </button>
              </div>
              <input
                className="text-input alias-url"
                placeholder="https://example.com/search?q={query}"
                value={alias.url_template}
                aria-label="Alias URL template"
                spellCheck={false}
                onChange={(event) =>
                  patch(index, { url_template: event.target.value })
                }
              />
            </div>
          ))}
        </div>
        <div style={{ marginTop: 10 }}>
          <button type="button" className="btn" onClick={add}>
            <Plus size={12} strokeWidth={2} />
            Add alias
          </button>
        </div>
      </Group>
      <Note>
        Built-in aliases ship with Flint. Delete any you do not want; they are
        stored in your settings file and never overwritten on update.
      </Note>
    </>
  );
}

function DataSection({ settings }: { settings: Settings }) {
  const update = useUpdate();
  const info = useApp((state) => state.info);
  const history = useApp((state) => state.history);
  const clearHistory = useApp((state) => state.clearHistory);
  const notify = useApp((state) => state.notify);
  const [confirmClear, setConfirmClear] = useState(false);
  const [confirmReset, setConfirmReset] = useState(false);
  const [confirmClipboard, setConfirmClipboard] = useState(false);

  return (
    <>
      <div className="section-title">Data & about</div>
      <div className="section-desc">
        Everything stays on this machine: settings.json plus a small SQLite file
        for usage and history.
      </div>
      <Group title="History">
        <Field
          name="Record history"
          description="Queries and opened items. Disabled in private mode."
        >
          <Toggle
            label="Record history"
            on={settings.history_enabled}
            onChange={(value) => update({ history_enabled: value })}
          />
        </Field>
        <Field
          name="Retention"
          description="Older entries are pruned on launch."
        >
          <Slider
            label="History retention"
            value={settings.history_retention_days}
            min={0}
            max={365}
            step={5}
            format={(value) => (value === 0 ? "keep" : `${value} d`)}
            onChange={(value) => update({ history_retention_days: value })}
          />
        </Field>
        <Field
          name="Stored history"
          description={`${history.length} recent entries loaded in this session.`}
        >
          {confirmClear ? (
            <div style={{ display: "flex", gap: 6 }}>
              <button
                type="button"
                className="btn sm ghost"
                onClick={() => setConfirmClear(false)}
              >
                Cancel
              </button>
              <button
                type="button"
                className="btn sm danger"
                onClick={() => {
                  setConfirmClear(false);
                  void clearHistory();
                }}
              >
                Clear history
              </button>
            </div>
          ) : (
            <button
              type="button"
              className="btn danger"
              onClick={() => setConfirmClear(true)}
            >
              Clear history
            </button>
          )}
        </Field>
      </Group>
      <Group title="Storage">
        <Field
          name="Data folder"
          description="Settings, database, and logs live here."
        >
          <button
            type="button"
            className="btn"
            onClick={() => {
              void call("open_data_dir").catch((error: unknown) =>
                notify(String(error), "error"),
              );
            }}
          >
            Open folder
          </button>
        </Field>
        <div className="mono-row">
          <span>Path</span>
          <span className="value">{info?.data_dir ?? "…"}</span>
        </div>
        <div className="mono-row">
          <span>Version</span>
          <span className="value">
            {info?.version ?? "0.1.0"} · Tauri {info?.tauri_version ?? "2"}
          </span>
        </div>
        <div className="mono-row">
          <span>Runtime</span>
          <span className="value">{info?.os ?? "windows"}</span>
        </div>
      </Group>
      <Group title="Clipboard">
        <Field
          name="Clipboard history"
          description="Text you copy, searchable under “clip”. Secrets marked by password managers are skipped."
        >
          <Toggle
            label="Clipboard history"
            on={settings.clipboard_history}
            onChange={(value) => update({ clipboard_history: value })}
          />
        </Field>
        <Field
          name="Keep last"
          description="Older entries are dropped automatically."
        >
          <Slider
            label="Clipboard entries"
            value={settings.clipboard_max_entries}
            min={50}
            max={1000}
            step={50}
            onChange={(value) => update({ clipboard_max_entries: value })}
          />
        </Field>
        <Field
          name="Stored clipboard"
          description="Clears every remembered copy. Your current clipboard is untouched."
        >
          {confirmClipboard ? (
            <div style={{ display: "flex", gap: 6 }}>
              <button
                type="button"
                className="btn sm ghost"
                onClick={() => setConfirmClipboard(false)}
              >
                Cancel
              </button>
              <button
                type="button"
                className="btn sm danger"
                onClick={() => {
                  setConfirmClipboard(false);
                  void call("clear_clipboard")
                    .then(() => notify("Clipboard history cleared", "ok"))
                    .catch((error: unknown) => notify(String(error), "error"));
                }}
              >
                Clear clipboard
              </button>
            </div>
          ) : (
            <button
              type="button"
              className="btn danger"
              onClick={() => setConfirmClipboard(true)}
            >
              Clear clipboard
            </button>
          )}
        </Field>
      </Group>

      <Group title="Defaults">
        <Field
          name="Restore defaults"
          description="Resets every setting on this screen. Files, browser data, and history stay untouched."
        >
          {confirmReset ? (
            <div style={{ display: "flex", gap: 6 }}>
              <button
                type="button"
                className="btn sm ghost"
                onClick={() => setConfirmReset(false)}
              >
                Cancel
              </button>
              <button
                type="button"
                className="btn sm danger"
                onClick={() => {
                  setConfirmReset(false);
                  void call<{ settings: Settings }>("reset_settings")
                    .then((result) => {
                      useApp.setState({ settings: result.settings });
                      notify("Settings restored to defaults", "ok");
                    })
                    .catch((error: unknown) =>
                      notify(String(error), "error"),
                    );
                }}
              >
                Restore everything
              </button>
            </div>
          ) : (
            <button
              type="button"
              className="btn"
              onClick={() => setConfirmReset(true)}
            >
              Restore defaults
            </button>
          )}
        </Field>
      </Group>

      <Group title="Privacy">
        <Field
          name="Private mode"
          description="Also available in Search. No usage, no history, no learning."
        >
          <Toggle
            label="Private mode"
            on={settings.private_mode}
            onChange={(value) => update({ private_mode: value })}
          />
        </Field>
      </Group>
      <Note>
        Flint only calls the network for pages you open and for the release
        check in About. No accounts, no telemetry.
      </Note>
    </>
  );
}

function About() {
  const info = useApp((state) => state.info);
  const settings = useApp((state) => state.settings);
  const update = useApp((state) => state.update);
  const phase = useApp((state) => state.updatePhase);
  const progress = useApp((state) => state.updateProgress);
  const error = useApp((state) => state.updateError);
  const checkUpdate = useApp((state) => state.checkUpdate);
  const installUpdate = useApp((state) => state.installUpdate);
  const updateSettings = useApp((state) => state.updateSettings);
  const notify = useApp((state) => state.notify);

  const open = (url: string) => {
    void call("open_link", { url }).catch((cause: unknown) =>
      notify(String(cause), "error"),
    );
  };

  const checking = phase === "checking";
  const busy = phase === "downloading" || phase === "installing";
  const percent =
    progress && progress.total > 0
      ? Math.min(100, Math.round((progress.received / progress.total) * 100))
      : 0;
  const size = update?.size
    ? `${(update.size / (1024 * 1024)).toFixed(1)} MB`
    : "";

  const badge = update?.available
    ? { tone: "new", text: `v${update.latest} ready` }
    : checking
      ? { tone: "busy", text: "Checking" }
      : update
        ? { tone: "ok", text: "Up to date" }
        : null;

  return (
    <>
      <div className="section-title">About</div>
      <div className="section-desc">
        Flint is a keyboard-first launcher for Windows, built to stay local and
        get out of the way.
      </div>

      <div className="about-hero">
        <div className="about-mark">
          <Logo size={30} />
        </div>
        <div className="about-ident">
          <div className="about-name">Flint</div>
          <div className="about-meta">
            Version {info?.version ?? "0.1.0"} · Windows · Tauri{" "}
            {info?.tauri_version ?? "2"}
          </div>
          <p className="about-tagline">Everything, one keystroke.</p>
        </div>
        {badge ? (
          <span className="about-badge" data-tone={badge.tone}>
            {badge.text}
          </span>
        ) : null}
      </div>

      <Group title="Updates">
        <Field
          name="Check at launch"
          description="One HTTPS request to GitHub when Flint starts. No account, no identifier, nothing else sent."
        >
          <Toggle
            label="Check at launch"
            on={settings?.check_updates ?? true}
            onChange={(value) => updateSettings({ check_updates: value })}
          />
        </Field>
        <Field
          name="Version"
          description={
            update && !update.available
              ? `You are on the newest release (${update.current}).`
              : "Ask GitHub for the newest release now."
          }
        >
          <button
            type="button"
            className="btn"
            disabled={checking || busy}
            onClick={() => void checkUpdate()}
          >
            {checking ? "Checking…" : "Check for updates"}
          </button>
        </Field>

        {error && !update?.available ? (
          <div
            className={
              error === "No release has been published yet."
                ? "about-hint"
                : "about-error"
            }
          >
            {error}
          </div>
        ) : null}

        {update?.available ? (
          <div className="update-panel">
            <div className="update-head">
              <div>
                <div className="update-title">Flint {update.latest}</div>
                <div className="update-meta">
                  {update.current} → {update.latest}
                  {size ? ` · ${size}` : ""}
                </div>
              </div>
              <button
                type="button"
                className="btn primary"
                disabled={busy}
                onClick={() => void installUpdate()}
              >
                {phase === "installing"
                  ? "Installing…"
                  : phase === "downloading"
                    ? `${percent}%`
                    : "Update now"}
              </button>
            </div>
            {update.notes ? <p className="update-notes">{update.notes}</p> : null}
            {busy || phase === "error" ? (
              <div className="update-bar" aria-hidden="true">
                <span style={{ width: `${phase === "error" ? 100 : percent}%` }} />
              </div>
            ) : null}
            <div className="update-foot">
              The installer is verified by SHA-256, then Flint restarts.
            </div>
          </div>
        ) : null}
      </Group>

      <Group title="Built by">
        <Field
          name="dragaditya"
          description="Designer and developer of Flint. Source, releases, and issues live on GitHub."
        >
          <button
            type="button"
            className="btn"
            onClick={() => open("https://github.com/dragaditya")}
          >
            @dragaditya
          </button>
        </Field>
        <div className="about-links">
          <button
            type="button"
            className="btn"
            onClick={() => open("https://github.com/dragaditya/flint")}
          >
            Source & releases
          </button>
          <button
            type="button"
            className="btn ghost"
            onClick={() => open("https://github.com/dragaditya/flint/issues/new")}
          >
            Report an issue
          </button>
        </div>
      </Group>

      <Group title="Privacy">
        <p className="about-copy">
          No accounts, no analytics, no crash reporting. Settings, history, and
          the index stay in this folder on your machine. The only request Flint
          makes on its own is the update check above, and it can be turned off.
        </p>
        <div className="mono-row">
          <span>Data folder</span>
          <span className="value">{info?.data_dir ?? "…"}</span>
        </div>
        <div className="mono-row">
          <span>License</span>
          <span className="value">Local-first · no telemetry</span>
        </div>
      </Group>
    </>
  );
}
