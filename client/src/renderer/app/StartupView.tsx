export function StartupView({ message }: { message: string }) {
  return (
    <main className="startup-view" aria-busy="true" aria-label="OrbitChat startup">
      <div className="brand-mark brand-mark--large" aria-hidden="true" />
      <h1 className="sr-only">OrbitChat</h1>
      <p>{message}</p>
      <div className="progress-track" aria-hidden="true">
        <span />
      </div>
    </main>
  );
}
