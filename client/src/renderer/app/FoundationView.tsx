import { ArrowRight, Check, MoonStar, Orbit, ShieldCheck, Sparkles } from "lucide-react";

import { usePreferences } from "../state/preferences";

const principles = [
  {
    icon: ShieldCheck,
    title: "Private by boundary",
    copy: "Sensitive desktop powers stay behind a narrow, validated bridge.",
  },
  {
    icon: Sparkles,
    title: "Quietly expressive",
    copy: "A calm visual rhythm keeps conversation—not chrome—at the center.",
  },
  {
    icon: Check,
    title: "Accessible by default",
    copy: "Keyboard paths, strong focus, scalable type, and reduced motion are built in.",
  },
];

export function FoundationView() {
  const theme = usePreferences((state) => state.theme);
  const setTheme = usePreferences((state) => state.setTheme);
  return (
    <main className="foundation" id="main-content">
      <header className="foundation__header">
        <a className="wordmark" href="#/welcome" aria-label="OrbitChat home">
          <span className="brand-mark" aria-hidden="true" />
          <span>OrbitChat</span>
        </a>
        <button
          className="icon-button"
          type="button"
          aria-label={`Use ${theme === "dark" ? "light" : "dark"} theme`}
          onClick={() => setTheme(theme === "dark" ? "light" : "dark")}
        >
          <MoonStar aria-hidden="true" size={19} />
        </button>
      </header>
      <section className="foundation__hero" aria-labelledby="foundation-title">
        <div className="foundation__copy">
          <p className="eyebrow">
            <Orbit aria-hidden="true" size={15} /> Desktop foundation
          </p>
          <h1 id="foundation-title">Conversation with room to breathe.</h1>
          <p className="lede">
            OrbitChat is shaping a focused home for direct messages, close communities, and clear
            calls—built for Windows and Linux.
          </p>
          <button
            className="button button--primary"
            type="button"
            disabled
            aria-describedby="foundation-status"
          >
            Enter workspace <ArrowRight aria-hidden="true" size={18} />
          </button>
          <p className="status-note" id="foundation-status">
            Deterministic adapters are being connected.
          </p>
        </div>
        <div className="orbit-preview" aria-hidden="true">
          <span className="orbit-preview__ring orbit-preview__ring--outer" />
          <span className="orbit-preview__ring orbit-preview__ring--inner" />
          <span className="orbit-preview__core" />
          <span className="orbit-preview__satellite" />
          <div className="orbit-preview__card">
            <span className="avatar avatar--mint">AK</span>
            <span>
              <strong>Ada</strong>
              <small>Sketching the next orbit</small>
            </span>
          </div>
        </div>
      </section>
      <section className="principles" aria-label="Product principles">
        {principles.map(({ icon: Icon, title, copy }) => (
          <article className="principle" key={title}>
            <Icon aria-hidden="true" size={21} />
            <h2>{title}</h2>
            <p>{copy}</p>
          </article>
        ))}
      </section>
    </main>
  );
}
