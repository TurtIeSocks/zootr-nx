/** How long each beep sounds, in seconds. */
const BEEP = 0.09;

/** The two beeps' pitches, in hertz. */
const SAVED = [880, 1320];
const FAILED = [330, 220];

/** Plays two short beeps, rising when it `worked` and falling when not:
 * heard over a game that covers the app. */
export function beeps(worked: boolean) {
  const audio = new AudioContext();
  const pitches = worked ? SAVED : FAILED;
  const gain = new GainNode(audio, { gain: 0.2 });
  gain.connect(audio.destination);
  pitches.forEach((frequency, i) => {
    const beep = new OscillatorNode(audio, { frequency });
    const at = audio.currentTime + i * BEEP * 1.5;
    beep.connect(gain);
    beep.start(at);
    beep.stop(at + BEEP);
    if (i === pitches.length - 1) beep.onended = () => void audio.close();
  });
}
