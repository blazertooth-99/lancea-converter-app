import { gsap } from 'gsap';

export interface EnterMotionOptions {
	y?: number;
	scale?: number;
	duration?: number;
	fromOpacity?: number;
	ease?: string;
}

export function prefersReducedMotion(): boolean {
	if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') {
		return false;
	}
	return window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

/**
 * GPU-composited entrance animation (transform + opacity only).
 * Always invoke inside a `gsap.context(() => ..., scope)` callback.
 */
export function animateEnter(el: HTMLElement, opts: EnterMotionOptions = {}): void {
	const {
		y = 6,
		scale = 1,
		duration = 0.18,
		fromOpacity = 0,
		ease = 'power2.out'
	} = opts;

	if (prefersReducedMotion()) {
		gsap.set(el, { y: 0, scale: 1, opacity: 1 });
		return;
	}

	const fromVars: gsap.TweenVars = { y, opacity: fromOpacity };
	const toVars: gsap.TweenVars = {
		y: 0,
		opacity: 1,
		duration,
		ease,
		clearProps: 'transform,opacity',
		overwrite: 'auto'
	};

	if (scale !== 1) {
		fromVars.scale = scale;
		toVars.scale = 1;
	}

	gsap.fromTo(el, fromVars, toVars);
}

/**
 * Moves a vertical active indicator rail using GPU-only `y` transform.
 * Always invoke inside a `gsap.context(() => ..., scope)` callback.
 */
export function animateSlideIndicator(
	indicatorEl: HTMLElement,
	targetEl: HTMLElement,
	immediate = false
): void {
	const parentRect = indicatorEl.offsetParent?.getBoundingClientRect();
	const targetRect = targetEl.getBoundingClientRect();
	if (!parentRect || targetRect.height <= 0) return;

	const indicatorHeight = indicatorEl.offsetHeight || 18;
	const targetY = targetRect.top - parentRect.top + (targetRect.height - indicatorHeight) / 2;

	if (immediate || prefersReducedMotion()) {
		gsap.set(indicatorEl, { y: targetY, opacity: 1 });
		return;
	}

	gsap.to(indicatorEl, {
		y: targetY,
		opacity: 1,
		duration: 0.2,
		ease: 'power3.out',
		overwrite: 'auto'
	});
}

/**
 * GPU-composited rotation for disclosure chevrons.
 * Always invoke inside a `gsap.context(() => ..., scope)` callback.
 */
export function animateRotate(el: HTMLElement, degrees: number, immediate = false): void {
	if (immediate || prefersReducedMotion()) {
		gsap.set(el, { rotation: degrees });
		return;
	}
	gsap.to(el, {
		rotation: degrees,
		duration: 0.16,
		ease: 'power2.out',
		overwrite: 'auto'
	});
}
