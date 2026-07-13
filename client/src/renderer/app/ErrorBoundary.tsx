import { Component, type ErrorInfo, type ReactNode } from "react";

interface ErrorBoundaryProps {
  children: ReactNode;
}

interface ErrorBoundaryState {
  failed: boolean;
}

export class ErrorBoundary extends Component<ErrorBoundaryProps, ErrorBoundaryState> {
  public state: ErrorBoundaryState = { failed: false };

  public static getDerivedStateFromError(): ErrorBoundaryState {
    return { failed: true };
  }

  public componentDidCatch(error: Error, info: ErrorInfo): void {
    // A production logger will receive redacted diagnostics when its contract is available.
    void error;
    void info;
  }

  public render(): ReactNode {
    if (!this.state.failed) return this.props.children;
    return (
      <main className="recovery-view" id="main-content">
        <div className="brand-mark brand-mark--large" aria-hidden="true" />
        <p className="eyebrow">Recovery mode</p>
        <h1>OrbitChat needs a fresh start</h1>
        <p>Your account data is safe. Reload the client to rebuild this view.</p>
        <button
          className="button button--primary"
          type="button"
          onClick={() => window.location.reload()}
        >
          Reload OrbitChat
        </button>
      </main>
    );
  }
}
