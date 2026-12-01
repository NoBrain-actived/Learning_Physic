import type { Entity, Keyframe, Vector3Data } from './types';

const z = (value: Vector3Data) => value.z ?? 0;

export function contactTime(entity: Entity, groundY: number): number {
  if (entity.motion.kind !== 'ballistic') return Number.POSITIVE_INFINITY;
  const { velocity, acceleration } = entity.motion;
  const bottom = entity.dimensions ? -entity.dimensions.y / 2 : entity.shape === 'sphere' ? -entity.size
    : entity.shape === 'box' || entity.shape === 'cylinder' ? -(entity.height ?? 1) / 2
    : entity.shape === 'line' || entity.shape === 'polyline' ? Math.min(...(entity.points ?? []).map(p => p.y)) : 0;
  const height = entity.position.y + bottom - groundY;
  if (!Number.isFinite(height) || !Number.isFinite(velocity.y) || !Number.isFinite(acceleration.y)) return Number.POSITIVE_INFINITY;
  if (height === 0 && velocity.y <= 0) return 0;
  if (acceleration.y === 0) return velocity.y < 0 ? -height / velocity.y : Number.POSITIVE_INFINITY;
  const scale = Math.max(Math.abs(velocity.y), Math.abs(acceleration.y), Math.abs(height));
  const normalizedVelocity = velocity.y / scale;
  const normalizedAcceleration = acceleration.y / scale;
  const normalizedHeight = height / scale;
  const quadratic = 0.5 * normalizedAcceleration;
  if (quadratic === 0) {
    if (height > 0 && acceleration.y < 0) {
      const sqrtHeight = Math.sqrt(height);
      const timeScale = Math.SQRT2 * sqrtHeight / Math.sqrt(-acceleration.y);
      const beta = (velocity.y / sqrtHeight) * (timeScale / sqrtHeight);
      if (Number.isFinite(timeScale) && Number.isFinite(beta)) {
        const sqrtDiscriminant = Math.hypot(beta, 2);
        const scaledTime = beta >= 0
          ? beta / 2 + sqrtDiscriminant / 2
          : 1 / (sqrtDiscriminant / 2 - beta / 2);
        return scaledTime * timeScale;
      }
    }
    return velocity.y < 0 ? -height / velocity.y : Number.POSITIVE_INFINITY;
  }
  const discriminant = normalizedVelocity ** 2 - 4 * quadratic * normalizedHeight;
  if (discriminant < 0) return Number.POSITIVE_INFINITY;
  const sqrtDiscriminant = Math.sqrt(discriminant);
  const signedRoot = normalizedVelocity < 0 ? -sqrtDiscriminant : sqrtDiscriminant;
  const q = -0.5 * (normalizedVelocity + signedRoot);
  const roots = q === 0
    ? [-normalizedVelocity / (2 * quadratic), -normalizedVelocity / (2 * quadratic)]
    : [q / quadratic, normalizedHeight / q];
  return roots.filter((time) => time >= 0 && normalizedVelocity + normalizedAcceleration * time <= 0)
    .reduce((earliest, time) => Math.min(earliest, time), Number.POSITIVE_INFINITY);
}

export function positionAt(entity: Entity, time: number, groundY: number | null): Required<Vector3Data> {
  const origin = { x: entity.position.x, y: entity.position.y, z: z(entity.position) };
  const motion = entity.motion;
  if (motion.kind === 'static') return origin;
  if (motion.kind === 'ballistic') {
    const t = motion.stopAtGround && groundY !== null ? Math.min(time, contactTime(entity, groundY)) : time;
    return {
      x: origin.x + motion.velocity.x * t + 0.5 * motion.acceleration.x * t * t,
      y: origin.y + motion.velocity.y * t + 0.5 * motion.acceleration.y * t * t,
      z: origin.z + z(motion.velocity) * t + 0.5 * z(motion.acceleration) * t * t,
    };
  }
  if (motion.kind === 'harmonic') {
    const product = motion.omega * time;
    const elapsedPhase = Number.isFinite(product) ? product % (2 * Math.PI) : multiplyModuloTau(motion.omega, time);
    const wave = Math.cos(elapsedPhase + motion.phase % (2 * Math.PI));
    return { x: origin.x + motion.amplitude.x * wave, y: origin.y + motion.amplitude.y * wave, z: origin.z + z(motion.amplitude) * wave };
  }
  return interpolate(motion.frames, time);
}

function multiplyModuloTau(left: number, right: number): number {
  if (!Number.isFinite(left) || !Number.isFinite(right)) return Number.NaN;
  const tau = 2 * Math.PI;
  let addend = Math.abs(left) % tau;
  let multiplier = Math.abs(right);
  let result = 0;
  let integer = Math.floor(multiplier);
  const fraction = multiplier - integer;
  while (integer >= 1) {
    if (integer % 2 >= 1) result = (result + addend) % tau;
    addend = (addend * 2) % tau;
    integer = Math.floor(integer / 2);
  }
  result = (result + addend * fraction) % tau;
  return (left < 0) !== (right < 0) ? -result : result;
}

function interpolate(frames: Keyframe[], time: number): Required<Vector3Data> {
  if (time <= 0) return point(frames[0]);
  for (let index = 1; index < frames.length; index += 1) {
    const end = frames[index];
    if (time <= end.t) {
      const start = frames[index - 1];
      const amount = (time - start.t) / (end.t - start.t);
      return {
        x: start.x + (end.x - start.x) * amount,
        y: start.y + (end.y - start.y) * amount,
        z: z(start) + (z(end) - z(start)) * amount,
      };
    }
  }
  return point(frames.at(-1)!);
}

function point(value: Vector3Data): Required<Vector3Data> {
  return { x: value.x, y: value.y, z: z(value) };
}

