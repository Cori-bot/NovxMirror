import { useEffect, useState } from 'react';

export function useTimer(startMs: number | null): string {
  const [elapsedSec, setElapsedSec] = useState(0);

  useEffect(() => {
    if (startMs === null) {
      setElapsedSec(0);
      return;
    }
    const compute = () => Math.max(0, Math.floor((Date.now() - startMs) / 1000));
    setElapsedSec(compute());
    const id = window.setInterval(() => setElapsedSec(compute()), 1000);
    return () => window.clearInterval(id);
  }, [startMs]);

  const hrs = Math.floor(elapsedSec / 3600);
  const mins = Math.floor((elapsedSec % 3600) / 60);
  const secs = elapsedSec % 60;
  const pad = (n: number) => String(n).padStart(2, '0');
  return hrs > 0 ? `${pad(hrs)}:${pad(mins)}:${pad(secs)}` : `${pad(mins)}:${pad(secs)}`;
}
