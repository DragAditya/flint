import { useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { ArrowLeft, ArrowRight, Lock } from "lucide-react";

import type { AppInfo } from "../lib/types";
import { useApp } from "../store/app";
import { Logo } from "./Logo";

interface Props {
  info: AppInfo | null;
}

const STEPS = 3;

export function Onboarding({ info }: Props) {
  const finish = useApp((state) => state.finishOnboarding);
  const settings = useApp((state) => state.settings);
  const motionLevel = useApp((state) => state.settings?.motion ?? "full");
  const [step, setStep] = useState(0);
  const [fileIndex, setFileIndex] = useState(true);
  const [launchAtLogin, setLaunchAtLogin] = useState(true);

  const hotkey = settings?.hotkey ?? "Alt+Space";
  const keys = hotkey.split("+");
  const animate = motionLevel !== "off";

  const slide = {
    initial: { opacity: 0, x: animate ? 18 : 0 },
    animate: { opacity: 1, x: 0 },
    exit: { opacity: 0, x: animate ? -18 : 0 },
    transition: { duration: animate ? 0.22 : 0, ease: [0.22, 0.61, 0.36, 1] as const },
  };

  return (
    <div className="onboarding" role="dialog" aria-label="Welcome to Flint">
      <div className="onboarding-top">
        <div className="brand-row">
          <Logo size={20} />
          <span className="wordmark">
            FLINT
          </span>
        </div>
        <span className="onboarding-version">v{info?.version ?? "0.1.0"}</span>
      </div>

      <div className="onboarding-main">
        <AnimatePresence mode="wait" initial={false}>
          {step === 0 ? (
            <motion.div className="tour-step" key="hotkey" {...slide}>
              <div className="onboarding-copy">
                <span className="tour-eyebrow">01 · summon</span>
                <h1>Everything on this machine, one keystroke away.</h1>
                <p className="lead">
                  Flint is a keyboard-first launcher. Press the hotkey, type, and
                  open anything: apps, files, folders, commands, arithmetic, or
                  the web.
                </p>
                <div className="features">
                  <div className="feature">
                    <span className="feature-index">01</span>
                    <span className="feature-text">
                      <b>Local-first.</b>{" "}
                      <span>No account, no telemetry, no background uploads.</span>
                    </span>
                  </div>
                  <div className="feature">
                    <span className="feature-index">02</span>
                    <span className="feature-text">
                      <b>Learns quietly.</b>{" "}
                      <span>What you open rises to the top, stored only on disk.</span>
                    </span>
                  </div>
                  <div className="feature">
                    <span className="feature-index">03</span>
                    <span className="feature-text">
                      <b>Fast by default.</b>{" "}
                      <span>Results appear as you type, ranked for what you meant.</span>
                    </span>
                  </div>
                </div>
              </div>
              <div className="onboarding-visual">
                <div className="hero-keys">
                  {keys.map((key, index) => (
                    <div
                      key={`${key}-${index}`}
                      style={{ display: "flex", alignItems: "center", gap: 9 }}
                    >
                      {index > 0 ? <span className="hero-plus">+</span> : null}
                      <div
                        className={
                          index === keys.length - 1 ? "hero-key accent" : "hero-key"
                        }
                      >
                        {key}
                      </div>
                    </div>
                  ))}
                </div>
                <div className="hero-caption">
                  Press to summon Flint from any app
                </div>
              </div>
            </motion.div>
          ) : null}

          {step === 1 ? (
            <motion.div className="tour-step" key="grammar" {...slide}>
              <div className="onboarding-copy">
                <span className="tour-eyebrow">02 · search grammar</span>
                <h1>Type less. Say exactly what you mean.</h1>
                <p className="lead">
                  Flint reads a few prefixes and operators. They are optional —
                  plain words still search everything.
                </p>
                <div className="tour-grammar">
                  <div className="tour-grammar-row">
                    <code>chrome</code>
                    <span>Everything, ranked. The web row joins when local matches are weak.</span>
                  </div>
                  <div className="tour-grammar-row">
                    <code>ext:pdf budget</code>
                    <span>Only PDFs. Also <code>type:</code>, <code>modified:</code>, <code>folder:</code>, <code>size:</code>.</span>
                  </div>
                  <div className="tour-grammar-row">
                    <code>!youtube</code>
                    <span>Browse every site alias. <code>!you</code> narrows the list.</span>
                  </div>
                  <div className="tour-grammar-row">
                    <code>&gt;update</code>
                    <span>Browse built-in Windows commands by name.</span>
                  </div>
                </div>
              </div>
              <div className="onboarding-visual tour-keys">
                <div className="tour-key-row">
                  <span className="kbd">!</span>
                  <span>sites</span>
                </div>
                <div className="tour-key-row">
                  <span className="kbd">&gt;</span>
                  <span>commands</span>
                </div>
                <div className="tour-key-row">
                  <span className="kbd">tab</span>
                  <span>actions</span>
                </div>
                <div className="tour-key-row">
                  <span className="kbd">ctrl ↵</span>
                  <span>reveal</span>
                </div>
                <div className="tour-caption">Every shortcut is shown in the footer.</div>
              </div>
            </motion.div>
          ) : null}

          {step === 2 ? (
            <motion.div className="tour-step" key="finish" {...slide}>
              <div className="onboarding-copy">
                <span className="tour-eyebrow">03 · make it yours</span>
                <h1>Two choices, then you are in.</h1>
                <p className="lead">
                  You can change both later in Settings. Nothing leaves this
                  machine either way.
                </p>
                <div className="onboarding-options" style={{ marginTop: 20 }}>
                  <label className="onboarding-option">
                    <input
                      type="checkbox"
                      checked={fileIndex}
                      onChange={(event) => setFileIndex(event.target.checked)}
                    />
                    <span>
                      <b>Index files and folders</b> from Desktop, Documents,
                      Downloads, and media libraries.
                    </span>
                  </label>
                  <label className="onboarding-option">
                    <input
                      type="checkbox"
                      checked={launchAtLogin}
                      onChange={(event) => setLaunchAtLogin(event.target.checked)}
                    />
                    <span>
                      <b>Launch at login</b> so the hotkey is always ready.
                    </span>
                  </label>
                </div>
              </div>
              <div className="onboarding-visual">
                <div className="tour-ready">
                  <div className="tour-ready-key">{keys.join(" + ")}</div>
                  <div className="hero-caption">is all you need to remember</div>
                </div>
              </div>
            </motion.div>
          ) : null}
        </AnimatePresence>
      </div>

      <div className="onboarding-bottom">
        <div className="tour-progress">
          {Array.from({ length: STEPS }).map((_, index) => (
            <button
              key={index}
              type="button"
              className={index === step ? "tour-dot active" : "tour-dot"}
              aria-label={`Step ${index + 1}`}
              onClick={() => setStep(index)}
            />
          ))}
          <span className="privacy-note">
            <Lock size={11} strokeWidth={1.8} />
            Stays on this PC
          </span>
        </div>
        <div className="tour-actions">
          {step > 0 ? (
            <button
              type="button"
              className="btn ghost"
              onClick={() => setStep((value) => Math.max(0, value - 1))}
            >
              <ArrowLeft size={13} strokeWidth={1.9} />
              Back
            </button>
          ) : null}
          {step < STEPS - 1 ? (
            <button
              type="button"
              className="btn primary"
              onClick={() => setStep((value) => Math.min(STEPS - 1, value + 1))}
            >
              Continue
              <ArrowRight size={13} strokeWidth={1.9} />
            </button>
          ) : (
            <button
              type="button"
              className="btn primary"
              onClick={() => void finish({ fileIndex, launchAtLogin })}
            >
              Start Flint
              <ArrowRight size={13} strokeWidth={1.9} />
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
