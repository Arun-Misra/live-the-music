import { useCallback, useEffect, useRef, type KeyboardEvent, type PointerEvent } from "react";
import {
  ensureLuminous,
  parseColor,
  shiftTonal,
  toCss,
  withAlpha,
  type Rgb,
} from "../lib/color";
import "./WavySeekBar.css";

export type WavePalette = { primary: string; secondary: string; tertiary: string };

export type WavySeekBarProps = {
  /** Playback position, 0..1. */
  progress: number;
  playing: boolean;
  /** Defaults to the theme's primary/secondary/tertiary roles. */
  palette?: Partial<WavePalette>;
  onSeek?: (fraction: number) => void;
  className?: string;
  label?: string;
};

const WAVE_CLOCK_WRAP_SECONDS = 93_600;
const BASE_STEP = 1.5;
const BASE_AMPS = [13, 10, 7.5];
const DRAG_AMPS = [1.2, 1.2, 1.2];
const AMP_ANIM_MS = 180;

const smootherstep = (input: number): number => {
  const t = Math.min(1, Math.max(0, input));
  return t * t * t * (t * (t * 6 - 15) + 10);
};

const wavePhase = (seconds: number, periodSeconds: number): number => {
  if (seconds === 0) return 0;
  const turn = (Math.PI * 2) / periodSeconds;
  return (seconds * turn) % (Math.PI * 2);
};

const readThemePalette = (): WavePalette => {
  const styles = getComputedStyle(document.documentElement);
  const read = (name: string, fallback: string) => styles.getPropertyValue(name).trim() || fallback;
  return {
    primary: read("--md-primary", "#c9fb00"),
    secondary: read("--md-secondary", "#9fd0d2"),
    tertiary: read("--md-tertiary", "#4fd6c4"),
  };
};

type WavePoints = { filled: Path2D; contour: Path2D };

/**
 * Port of `AndroidWavySeekBarPort`: three layered sine waves clipped to the
 * played portion of the track, a liquid fill under the top wave, and a glowing
 * thumb. Waves freeze and flatten while the user drags.
 */
export function WavySeekBar({
  progress,
  playing,
  palette,
  onSeek,
  className,
  label = "Seek",
}: WavySeekBarProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const progressRef = useRef(progress);
  const playingRef = useRef(playing);
  const draggingRef = useRef(false);
  const dragFractionRef = useRef<number | null>(null);
  const clockRef = useRef(0);
  const paletteRef = useRef<WavePalette>(readThemePalette());
  const ampAnimRef = useRef({
    from: [...BASE_AMPS],
    to: [...BASE_AMPS],
    start: 0,
  });
  const frameRef = useRef<number | null>(null);

  const resolved = (): WavePalette => ({ ...paletteRef.current, ...palette });
  const resolvedRef = useRef(resolved);
  resolvedRef.current = resolved;

  progressRef.current = progress;
  playingRef.current = playing;

  const ampsAt = (now: number): number[] => {
    const anim = ampAnimRef.current;
    const t = Math.min(1, Math.max(0, (now - anim.start) / AMP_ANIM_MS));
    const eased = 1 - Math.pow(1 - t, 3);
    return anim.to.map((target, index) => anim.from[index] + (target - anim.from[index]) * eased);
  };

  const setAmps = (target: number[]) => {
    const now = performance.now();
    ampAnimRef.current = { from: ampsAt(now), to: target, start: now };
  };

  const draw = useCallback(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const width = canvas.clientWidth;
    const height = canvas.clientHeight;
    if (width <= 0 || height <= 0) return;
    const dpr = window.devicePixelRatio || 1;
    if (canvas.width !== Math.round(width * dpr) || canvas.height !== Math.round(height * dpr)) {
      canvas.width = Math.round(width * dpr);
      canvas.height = Math.round(height * dpr);
    }
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, width, height);

    const shown = Math.min(1, Math.max(0, dragFractionRef.current ?? progressRef.current));
    const centerY = height / 2 + 7;
    const thumbX = Math.min(width, Math.max(0, shown * width));
    const baseThickness = 4.5;
    const halfThickness = baseThickness / 2;
    const bottomY = centerY + halfThickness;
    const topBaselineY = centerY - halfThickness;
    const thumbRadius = 7.5;
    const transitionLength = 44;

    const theme = resolvedRef.current();
    const primary = ensureLuminous(parseColor(theme.primary), 0.38);
    const secondary = ensureLuminous(parseColor(theme.secondary), 0.32);
    const tertiary = ensureLuminous(parseColor(theme.tertiary), 0.28);

    // Inactive capsule.
    ctx.strokeStyle = "rgba(255, 255, 255, 0.22)";
    ctx.lineWidth = baseThickness;
    ctx.lineCap = "round";
    ctx.beginPath();
    ctx.moveTo(0, centerY);
    ctx.lineTo(width, centerY);
    ctx.stroke();

    if (thumbX > 0) {
      const layer1Light = shiftTonal(tertiary, 0.18, 0.85);
      const layer1Dark = shiftTonal(tertiary, -0.06, 1.15);
      const layer2Dark = shiftTonal(secondary, -0.08, 1.15);
      const layer2Light = shiftTonal(secondary, 0.18, 0.85);
      const layer3Light = shiftTonal(primary, 0.2, 0.9);
      const layer3Dark = shiftTonal(primary, -0.05, 1.15);
      const thumbColor = shiftTonal(primary, 0.06, 1.05);

      ctx.save();
      ctx.beginPath();
      ctx.roundRect(-halfThickness, 0, thumbX + halfThickness * 2, height, halfThickness);
      ctx.clip();

      const buildWave = (
        wavelength: number,
        amplitude: number,
        phase: number,
      ): WavePoints => {
        const filled = new Path2D();
        const contour = new Path2D();
        filled.moveTo(0, bottomY);
        filled.lineTo(0, topBaselineY);
        contour.moveTo(0, topBaselineY);
        const effectiveTransition = Math.min(transitionLength, thumbX * 0.48);
        const invTransition = effectiveTransition > 0 ? 1 / effectiveTransition : 0;
        const k = (Math.PI * 2) / wavelength;
        let x = 0;
        while (x < thumbX) {
          const startEnv = invTransition > 0 ? smootherstep(x * invTransition) : 1;
          const endEnv = invTransition > 0 ? smootherstep((thumbX - x) * invTransition) : 1;
          const envelope = startEnv * endEnv;
          const waveHeight = (0.5 + 0.5 * Math.sin(x * k - phase)) * amplitude * envelope;
          const y = topBaselineY - waveHeight;
          filled.lineTo(x, y);
          contour.lineTo(x, y);
          x += BASE_STEP;
        }
        filled.lineTo(thumbX, topBaselineY);
        contour.lineTo(thumbX, topBaselineY);
        filled.lineTo(thumbX, bottomY);
        filled.closePath();
        return { filled, contour };
      };

      const elapsed = playingRef.current && !draggingRef.current ? clockRef.current : 0;
      const amps = ampsAt(performance.now());
      const layer1 = buildWave(160, amps[0], wavePhase(elapsed, 2.4) + 2.2);
      const layer2 = buildWave(125, amps[1], wavePhase(elapsed, 1.8) + 1.2);
      const layer3 = buildWave(95, amps[2], wavePhase(elapsed, 1.3));

      const activeWidth = Math.max(1, thumbX);
      const horizontal = (stops: [Rgb, number][]) => {
        const gradient = ctx.createLinearGradient(0, 0, activeWidth, 0);
        stops.forEach(([color, alpha]) => gradient.addColorStop(0, toCss(color, alpha)));
        return gradient;
      };

      ctx.lineJoin = "round";
      ctx.lineCap = "round";

      ctx.strokeStyle = horizontal([
        [layer1Light, 0.44],
        [layer1Dark, 0.34],
      ]);
      ctx.lineWidth = 1;
      ctx.stroke(layer1.contour);

      ctx.strokeStyle = horizontal([
        [layer2Dark, 0.74],
        [layer2Light, 0.64],
      ]);
      ctx.lineWidth = 1.2;
      ctx.stroke(layer2.contour);

      ctx.strokeStyle = horizontal([
        [layer3Light, 0.98],
        [layer3Dark, 0.92],
      ]);
      ctx.lineWidth = 1.6;
      ctx.stroke(layer3.contour);

      // Liquid body under the top wave.
      const body = ctx.createLinearGradient(0, 0, 0, bottomY);
      body.addColorStop(0, toCss(withAlpha(layer3Light, 0.28)));
      body.addColorStop(1, toCss(withAlpha(layer3Light, 0)));
      ctx.fillStyle = body;
      ctx.fill(layer3.filled);

      const baseline = ctx.createLinearGradient(0, 0, activeWidth, 0);
      baseline.addColorStop(0, toCss(layer3Light));
      baseline.addColorStop(1, toCss(layer3Dark));
      ctx.strokeStyle = baseline;
      ctx.lineWidth = baseThickness;
      ctx.beginPath();
      ctx.moveTo(0, centerY);
      ctx.lineTo(thumbX, centerY);
      ctx.stroke();

      ctx.restore();

      // Thumb: glow, body, rim.
      ctx.fillStyle = toCss(thumbColor, 0.35);
      ctx.beginPath();
      ctx.arc(thumbX, centerY, thumbRadius + 3.5, 0, Math.PI * 2);
      ctx.fill();

      ctx.fillStyle = toCss(thumbColor);
      ctx.beginPath();
      ctx.arc(thumbX, centerY, thumbRadius, 0, Math.PI * 2);
      ctx.fill();

      ctx.strokeStyle = "rgba(255, 255, 255, 0.55)";
      ctx.lineWidth = 1.2;
      ctx.beginPath();
      ctx.arc(thumbX, centerY, thumbRadius, 0, Math.PI * 2);
      ctx.stroke();
    }
  }, []);

  // Track the theme palette and repaint on theme/font changes.
  useEffect(() => {
    const root = document.documentElement;
    const refresh = () => {
      paletteRef.current = readThemePalette();
      draw();
    };
    refresh();
    const observer = new MutationObserver(refresh);
    observer.observe(root, { attributes: true, attributeFilter: ["style", "class", "data-theme"] });
    return () => observer.disconnect();
  }, [draw]);

  // Wave animation loop; also repaints whenever playing toggles.
  useEffect(() => {
    draw();
    if (!playing) {
      clockRef.current = 0;
      draw();
      return;
    }
    let last = performance.now();
    const tick = (now: number) => {
      const delta = (now - last) / 1000;
      last = now;
      if (!draggingRef.current) {
        clockRef.current = (clockRef.current + delta) % WAVE_CLOCK_WRAP_SECONDS;
      }
      draw();
      frameRef.current = requestAnimationFrame(tick);
    };
    frameRef.current = requestAnimationFrame(tick);
    return () => {
      if (frameRef.current !== null) cancelAnimationFrame(frameRef.current);
      frameRef.current = null;
    };
  }, [playing, draw]);

  // Keep the painted position in sync while paused.
  useEffect(() => {
    if (!playing) draw();
  }, [progress, playing, draw]);

  // Repaint on resize so the canvas backing store stays crisp.
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const observer = new ResizeObserver(() => draw());
    observer.observe(canvas);
    return () => observer.disconnect();
  }, [draw]);

  const fractionFor = (clientX: number): number => {
    const canvas = canvasRef.current;
    if (!canvas) return 0;
    const rect = canvas.getBoundingClientRect();
    return Math.min(1, Math.max(0, (clientX - rect.left) / rect.width));
  };

  const beginDrag = (event: PointerEvent<HTMLCanvasElement>) => {
    event.currentTarget.setPointerCapture(event.pointerId);
    draggingRef.current = true;
    setAmps(DRAG_AMPS);
    const fraction = fractionFor(event.clientX);
    dragFractionRef.current = fraction;
    onSeek?.(fraction);
    draw();
  };

  const moveDrag = (event: PointerEvent<HTMLCanvasElement>) => {
    if (!draggingRef.current) return;
    const fraction = fractionFor(event.clientX);
    dragFractionRef.current = fraction;
    onSeek?.(fraction);
    draw();
  };

  const endDrag = () => {
    if (!draggingRef.current) return;
    draggingRef.current = false;
    dragFractionRef.current = null;
    setAmps(BASE_AMPS);
    draw();
  };

  const onKeyDown = (event: KeyboardEvent<HTMLCanvasElement>) => {
    const step = event.shiftKey ? 0.1 : 0.02;
    if (event.key === "ArrowRight" || event.key === "ArrowUp") {
      event.preventDefault();
      onSeek?.(Math.min(1, progress + step));
    } else if (event.key === "ArrowLeft" || event.key === "ArrowDown") {
      event.preventDefault();
      onSeek?.(Math.max(0, progress - step));
    } else if (event.key === "Home") {
      event.preventDefault();
      onSeek?.(0);
    } else if (event.key === "End") {
      event.preventDefault();
      onSeek?.(1);
    }
  };

  const classes = ["wavy-seek"];
  if (className) classes.push(className);

  return (
    <canvas
      ref={canvasRef}
      className={classes.join(" ")}
      role="slider"
      tabIndex={0}
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(progress * 100)}
      onPointerDown={beginDrag}
      onPointerMove={moveDrag}
      onPointerUp={endDrag}
      onPointerCancel={endDrag}
      onKeyDown={onKeyDown}
    />
  );
}
