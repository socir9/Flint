import { ArrowRight, Eye, EyeOff, ShieldCheck } from "lucide-react";
import { useState, type FormEvent } from "react";

import { useWorkspace } from "../../state/workspace";

type AuthMode = "login" | "register";

function formText(data: FormData, key: string): string {
  const value = data.get(key);
  return typeof value === "string" ? value : "";
}

export function AuthScreen() {
  const { clearError, login, register, state } = useWorkspace();
  const [mode, setMode] = useState<AuthMode>("login");
  const [showPassword, setShowPassword] = useState(false);

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const data = new FormData(event.currentTarget);
    if (mode === "login") {
      await login({
        identifier: formText(data, "identifier"),
        password: formText(data, "password"),
      });
    } else {
      await register({
        email: formText(data, "email"),
        username: formText(data, "username"),
        displayName: formText(data, "displayName"),
        password: formText(data, "password"),
      });
    }
  }

  function switchMode(nextMode: AuthMode) {
    clearError();
    setMode(nextMode);
  }

  const busy = state.authStatus === "authenticating" || state.authStatus === "loading-workspace";

  return (
    <main className="auth-screen" id="main-content">
      <section className="auth-story" aria-label="OrbitChat introduction">
        <a className="wordmark" href="#/welcome" aria-label="OrbitChat welcome">
          <span className="brand-mark" aria-hidden="true" />
          OrbitChat
        </a>
        <div className="auth-story__copy">
          <p className="eyebrow">Your people, within reach</p>
          <h1>Settle into the conversation.</h1>
          <p>
            A calm desktop space for close friends, focused communities, and the moments between.
          </p>
        </div>
        <div className="auth-safety-note">
          <ShieldCheck size={20} aria-hidden="true" />
          <span>
            <strong>Private by design</strong>
            Persistent credentials stay outside the web renderer.
          </span>
        </div>
      </section>

      <section className="auth-panel" aria-labelledby="auth-title">
        <div className="auth-panel__inner">
          <div className="segmented-control" aria-label="Authentication mode">
            <button
              aria-pressed={mode === "login"}
              onClick={() => switchMode("login")}
              type="button"
            >
              Sign in
            </button>
            <button
              aria-pressed={mode === "register"}
              onClick={() => switchMode("register")}
              type="button"
            >
              Create account
            </button>
          </div>

          <header className="auth-panel__heading">
            <p className="eyebrow">{mode === "login" ? "Welcome back" : "Start an orbit"}</p>
            <h2 id="auth-title">
              {mode === "login" ? "Sign in to your space" : "Make your account"}
            </h2>
            <p>
              {mode === "login"
                ? "Use ada and orbit-demo to explore the deterministic preview."
                : "Choose a name people will recognize."}
            </p>
          </header>

          <form className="auth-form" onSubmit={(event) => void submit(event)}>
            {mode === "register" && (
              <>
                <label>
                  Display name
                  <input
                    autoComplete="name"
                    name="displayName"
                    placeholder="How people see you"
                    required
                  />
                </label>
                <label>
                  Username
                  <input
                    autoCapitalize="none"
                    autoComplete="username"
                    minLength={3}
                    name="username"
                    pattern="[a-zA-Z0-9._-]+"
                    placeholder="your.handle"
                    required
                  />
                </label>
                <label>
                  Email
                  <input
                    autoComplete="email"
                    name="email"
                    placeholder="you@example.com"
                    required
                    type="email"
                  />
                </label>
              </>
            )}
            {mode === "login" && (
              <label>
                Email or username
                <input
                  autoCapitalize="none"
                  autoComplete="username"
                  defaultValue="ada"
                  name="identifier"
                  required
                />
              </label>
            )}
            <label>
              Password
              <span className="password-field">
                <input
                  autoComplete={mode === "login" ? "current-password" : "new-password"}
                  defaultValue={mode === "login" ? "orbit-demo" : undefined}
                  minLength={8}
                  name="password"
                  required
                  type={showPassword ? "text" : "password"}
                />
                <button
                  aria-label={showPassword ? "Hide password" : "Show password"}
                  onClick={() => setShowPassword((visible) => !visible)}
                  type="button"
                >
                  {showPassword ? <EyeOff size={18} /> : <Eye size={18} />}
                </button>
              </span>
            </label>

            {state.error && (
              <div className="form-error" role="alert">
                {state.error}
              </div>
            )}

            <button className="button button--primary auth-submit" disabled={busy} type="submit">
              {busy ? "Opening your workspace…" : mode === "login" ? "Sign in" : "Create account"}
              {!busy && <ArrowRight size={18} aria-hidden="true" />}
            </button>
          </form>
        </div>
      </section>
    </main>
  );
}
