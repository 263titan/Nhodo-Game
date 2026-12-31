let audioContext: AudioContext | null = null;

/** A short, quiet stone-on-stone tap; created only after a player's gesture. */
export function playStoneContact(seed = 0): void {
  if (typeof window === "undefined" || typeof window.AudioContext === "undefined") return;

  audioContext ??= new window.AudioContext();
  if (audioContext.state === "suspended") void audioContext.resume();

  const now = audioContext.currentTime;
  const oscillator = audioContext.createOscillator();
  const gain = audioContext.createGain();
  const pitch = 132 + (Math.abs(seed) % 7) * 13;

  oscillator.type = "triangle";
  oscillator.frequency.setValueAtTime(pitch, now);
  oscillator.frequency.exponentialRampToValueAtTime(pitch * 0.58, now + 0.12);
  gain.gain.setValueAtTime(0.0001, now);
  gain.gain.exponentialRampToValueAtTime(0.038, now + 0.008);
  gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.16);

  oscillator.connect(gain);
  gain.connect(audioContext.destination);
  oscillator.start(now);
  oscillator.stop(now + 0.17);
}
