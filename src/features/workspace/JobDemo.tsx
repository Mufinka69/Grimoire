import { useRef, useState } from "react";
import type { JobPort, JobSnapshot } from "../../platform/contracts/jobs";

const labels = {
  queued: "Oczekuje",
  running: "W toku",
  succeeded: "Zakończono",
  failed: "Zadanie nie powiodło się",
  cancelled: "Anulowano",
};

export function JobDemo({ jobs }: { jobs: JobPort }) {
  const [snapshot, setSnapshot] = useState<JobSnapshot>();
  const [watching, setWatching] = useState(false);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState("");
  const streamGeneration = useRef(0);
  const active = snapshot?.status === "queued" || snapshot?.status === "running";

  async function watch(jobId?: string) {
    const generation = ++streamGeneration.current;
    const receive = (next: JobSnapshot) => {
      if (streamGeneration.current !== generation) return;
      setSnapshot((previous) => previous?.jobId === next.jobId && previous.sequence >= next.sequence ? previous : next);
    };
    setPending(true);
    setError("");
    try {
      receive(await (jobId ? jobs.attach(jobId, receive) : jobs.startDemo(receive)));
      setWatching(true);
    } catch {
      setError(jobId ? "Nie udało się odczytać stanu zadania." : "Nie udało się uruchomić zadania próbnego.");
    } finally {
      setPending(false);
    }
  }

  async function cancel(jobId: string) {
    setPending(true);
    setError("");
    try {
      const next = await jobs.cancel(jobId);
      setSnapshot((previous) => previous?.jobId === jobId && previous.sequence < next.sequence ? next : previous);
    } catch {
      setError("Nie udało się anulować zadania.");
    } finally {
      setPending(false);
    }
  }

  return (
    <section className="job-demo" aria-label="Próba działania zadań">
      <button type="button" disabled={pending || active} onClick={() => void watch()}>Uruchom zadanie próbne</button>
      {snapshot && (
        <>
          <output>{watching ? labels[snapshot.status] : "Podgląd wstrzymany"}</output>
          <progress aria-label="Postęp zadania" value={snapshot.completedSteps} max={snapshot.totalSteps} />
          {active && <button type="button" disabled={pending} onClick={() => void cancel(snapshot.jobId)}>Anuluj zadanie</button>}
          {active && watching && (
            <button type="button" disabled={pending} onClick={() => {
              streamGeneration.current++;
              setWatching(false);
            }}>Wstrzymaj podgląd</button>
          )}
          {!watching && <button type="button" disabled={pending} onClick={() => void watch(snapshot.jobId)}>Wznów podgląd</button>}
        </>
      )}
      {error && <span role="alert">{error}</span>}
    </section>
  );
}
