import { useCallback, useState } from "react";

/* -------------------------------------------------------------------------- */
/* Compose-parity Material 3 Expressive motion timings & spring presets       */
/* -------------------------------------------------------------------------- */

export type ExpressiveSpring = {
  dampingRatio: number;
  stiffness: number;
  duration: number;
  easing: string;
};

const spatialFastSpring: ExpressiveSpring = {
  dampingRatio: 0.75,
  stiffness: 1500,
  duration: 160,
  easing: "cubic-bezier(0.34, 1.56, 0.64, 1)",
};

const spatialDefaultSpring: ExpressiveSpring = {
  dampingRatio: 0.8,
  stiffness: 650,
  duration: 280,
  easing: "cubic-bezier(0.22, 1.2, 0.36, 1)",
};

const spatialSlowSpring: ExpressiveSpring = {
  dampingRatio: 0.85,
  stiffness: 400,
  duration: 360,
  easing: "cubic-bezier(0.25, 1.1, 0.4, 1)",
};

const effectsFastSpring: ExpressiveSpring = {
  dampingRatio: 1,
  stiffness: 1500,
  duration: 160,
  easing: "cubic-bezier(0.2, 0, 0, 1)",
};

const effectsDefaultSpring: ExpressiveSpring = {
  dampingRatio: 1,
  stiffness: 700,
  duration: 250,
  easing: "cubic-bezier(0.2, 0, 0, 1)",
};

const effectsSlowSpring: ExpressiveSpring = {
  dampingRatio: 1,
  stiffness: 400,
  duration: 360,
  easing: "cubic-bezier(0.2, 0, 0, 1)",
};

export type ExpressiveTransition = {
  fadeIn?: { duration: number; easing: string };
  fadeOut?: { duration: number; easing: string };
  slideIn?: { offset: number; duration: number; easing: string };
  slideOut?: { offset: number; duration: number; easing: string };
  scaleIn?: { from: number; duration: number; easing: string };
  scaleOut?: { to: number; duration: number; easing: string };
};

export const PortExpressiveMotion = {
  Quick: 160,
  Standard: 300,
  Emphasized: 440,

  spatialFast: <_T = unknown>(): ExpressiveSpring => spatialFastSpring,
  spatialDefault: <_T = unknown>(): ExpressiveSpring => spatialDefaultSpring,
  spatialSlow: <_T = unknown>(): ExpressiveSpring => spatialSlowSpring,
  spatialSpring: <_T = unknown>(): ExpressiveSpring => spatialDefaultSpring,
  effectsFast: <_T = unknown>(): ExpressiveSpring => effectsFastSpring,
  effectsDefault: <_T = unknown>(): ExpressiveSpring => effectsDefaultSpring,
  effectsSlow: <_T = unknown>(): ExpressiveSpring => effectsSlowSpring,
  smoothSpring: <_T = unknown>(): ExpressiveSpring => effectsDefaultSpring,

  forwardEnter: (): ExpressiveTransition => ({
    fadeIn: { duration: effectsDefaultSpring.duration, easing: effectsDefaultSpring.easing },
    slideIn: { offset: 0.1, duration: spatialDefaultSpring.duration, easing: spatialDefaultSpring.easing },
    scaleIn: { from: 0.96, duration: spatialFastSpring.duration, easing: spatialFastSpring.easing },
  }),
  forwardExit: (): ExpressiveTransition => ({
    fadeOut: { duration: effectsFastSpring.duration, easing: effectsFastSpring.easing },
    scaleOut: { to: 0.985, duration: effectsDefaultSpring.duration, easing: effectsDefaultSpring.easing },
  }),
  backEnter: (): ExpressiveTransition => ({
    fadeIn: { duration: effectsDefaultSpring.duration, easing: effectsDefaultSpring.easing },
    slideIn: { offset: -1 / 12, duration: spatialDefaultSpring.duration, easing: spatialDefaultSpring.easing },
    scaleIn: { from: 0.96, duration: spatialFastSpring.duration, easing: spatialFastSpring.easing },
  }),
  backExit: (): ExpressiveTransition => ({
    fadeOut: { duration: effectsFastSpring.duration, easing: effectsFastSpring.easing },
    slideOut: { offset: 1 / 12, duration: spatialDefaultSpring.duration, easing: spatialDefaultSpring.easing },
    scaleOut: { to: 0.985, duration: effectsDefaultSpring.duration, easing: effectsDefaultSpring.easing },
  }),
};

/* Aliases matching the Compose object and common import styles. */
export const ExpressiveMotion = PortExpressiveMotion;
export const expressiveMotion = PortExpressiveMotion;
export const motion = PortExpressiveMotion;

/* -------------------------------------------------------------------------- */
/* Press-scale helpers                                                        */
/* -------------------------------------------------------------------------- */

export function useExpressivePressScale(targetScale: number = 0.96) {
  const [pressed, setPressed] = useState(false);
  const spring = PortExpressiveMotion.spatialFast();
  const scale = pressed ? targetScale : 1;

  const handlers = {
    onPointerDown: () => setPressed(true),
    onPointerUp: () => setPressed(false),
    onPointerCancel: () => setPressed(false),
    onPointerLeave: () => setPressed(false),
  };

  const style = {
    transform: `scale(${scale})`,
    transformOrigin: "center",
    transition: `transform ${spring.duration}ms ${spring.easing}`,
    willChange: "transform" as const,
  };

  return { pressed, scale, handlers, style };
}

export const usePortExpressivePressScale = useExpressivePressScale;
export const rememberPortExpressivePressScale = useExpressivePressScale;
export const rememberExpressivePressScale = useExpressivePressScale;

/* Compose-style "modifier" alias: returns the same hook result. */
export const portExpressivePressScale = useExpressivePressScale;
export const expressivePressScale = useExpressivePressScale;

export function useExpressiveBounceClickable(options?: {
  enabled?: boolean;
  targetScale?: number;
  onClick?: () => void;
}) {
  const { enabled = true, targetScale = 0.96, onClick } = options ?? {};
  const press = useExpressivePressScale(targetScale);

  const handleClick = useCallback(() => {
    if (!enabled) return;
    onClick?.();
  }, [enabled, onClick]);

  return {
    ...press,
    enabled,
    onClick: handleClick,
  };
}

export const usePortExpressiveBounceClickable = useExpressiveBounceClickable;
export const rememberPortExpressiveBounceClickable = useExpressiveBounceClickable;
export const portExpressiveBounceClickable = useExpressiveBounceClickable;
export const expressiveBounceClickable = useExpressiveBounceClickable;
