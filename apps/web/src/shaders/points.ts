// Flow particles: round, soft-edged sprites tinted by speed.

export const pointsVertex = /* glsl */ `
attribute float aScalar;
uniform float uSize;
uniform float uMax;
varying float vSpeed;
void main() {
  vec4 mv = modelViewMatrix * vec4(position, 1.0);
  vSpeed = clamp(aScalar / max(uMax, 1e-6), 0.0, 1.0);
  gl_PointSize = uSize * (0.75 + 0.6 * vSpeed);
  gl_Position = projectionMatrix * mv;
}
`;

export const pointsFragment = /* glsl */ `
uniform vec3 uSlow;
uniform vec3 uFast;
uniform float uOpacity;
varying float vSpeed;
void main() {
  vec2 c = gl_PointCoord - 0.5;
  float r = length(c) * 2.0;
  float a = 1.0 - smoothstep(0.55, 1.0, r);
  if (a < 0.02) discard;
  gl_FragColor = vec4(mix(uSlow, uFast, vSpeed), a * uOpacity);
}
`;
