// Materials for the shape library: lit two-sided sheets (open surfaces,
// one-sided surfaces and shapes from four dimensions), flat colour fills,
// point clouds, and the two fractals drawn per pixel: the Mandelbrot and Julia
// sets on a plane, and the Mandelbulb ray-marched inside a box.

import { studio } from "./studio";

const ramp = /* glsl */ `
uniform vec3 uRamp[5];
vec3 ramp(float t) {
  float x = clamp(t, 0.0, 1.0) * 4.0;
  int i = int(min(floor(x), 3.0));
  float f = x - float(i);
  vec3 a = uRamp[0];
  vec3 b = uRamp[1];
  if (i == 1) { a = uRamp[1]; b = uRamp[2]; }
  else if (i == 2) { a = uRamp[2]; b = uRamp[3]; }
  else if (i == 3) { a = uRamp[3]; b = uRamp[4]; }
  return mix(a, b, f);
}
`;

export const sheetVertex = /* glsl */ `
attribute float aScalar;
varying vec3 vNormalWorld;
varying vec3 vWorld;
varying float vScalar;
void main() {
  vec4 world = modelMatrix * vec4(position, 1.0);
  vWorld = world.xyz;
  vNormalWorld = normalize(mat3(modelMatrix) * normal);
  vScalar = aScalar;
  gl_Position = projectionMatrix * viewMatrix * world;
}
`;

/** Both sides lit, the back a shade darker, so a one-sided surface reads as one sheet turning over. */
export const sheetFragment = /* glsl */ `
uniform vec3 uTint;
uniform vec3 uBack;
uniform vec3 uRim;
uniform float uHasVal;
uniform float uOpacity;
uniform float uDark;
varying vec3 vNormalWorld;
varying vec3 vWorld;
varying float vScalar;
${studio}
${ramp}
void main() {
  vec3 n = normalize(vNormalWorld);
  if (!gl_FrontFacing) n = -n;
  vec3 v = normalize(cameraPosition - vWorld);
  float key = keyLight(n);
  float spec = studioLight(reflect(-v, n));
  vec3 base = uHasVal > 0.5 ? ramp(vScalar) : (gl_FrontFacing ? uTint : uBack);
  vec3 col = base * (0.5 + 0.5 * key) + spec * (uDark > 0.5 ? 0.16 : 0.22);
  float rim = pow(1.0 - abs(dot(n, v)), 3.0);
  col = mix(col, uRim, rim * 0.18);
  gl_FragColor = vec4(col, uOpacity);
}
`;

export const fillVertex = /* glsl */ `
attribute float aScalar;
varying float vScalar;
void main() {
  vScalar = aScalar;
  gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
}
`;

export const fillFragment = /* glsl */ `
uniform vec3 uColor;
uniform float uHasVal;
uniform float uOpacity;
varying float vScalar;
${ramp}
void main() {
  gl_FragColor = vec4(uHasVal > 0.5 ? ramp(vScalar) : uColor, uOpacity);
}
`;

export const pointVertex = /* glsl */ `
attribute float aScalar;
uniform float uSize;
varying float vScalar;
void main() {
  vScalar = aScalar;
  gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
  gl_PointSize = uSize;
}
`;

export const pointFragment = /* glsl */ `
uniform vec3 uColor;
uniform float uHasVal;
uniform float uOpacity;
varying float vScalar;
${ramp}
void main() {
  vec2 d = gl_PointCoord * 2.0 - 1.0;
  float r = dot(d, d);
  if (r > 1.0) discard;
  gl_FragColor = vec4(uHasVal > 0.5 ? ramp(vScalar) : uColor, uOpacity * (1.0 - smoothstep(0.55, 1.0, r)));
}
`;

export const planeVertex = /* glsl */ `
varying vec2 vPlan;
void main() {
  vec4 world = modelMatrix * vec4(position, 1.0);
  vPlan = world.xy;
  gl_Position = projectionMatrix * viewMatrix * world;
}
`;

/**
 * Escape time with smooth colouring. Inside the set is ink; outside, colour
 * climbs the ramp toward the boundary and fades to the paper far from it.
 */
export const escapeFragment = /* glsl */ `
uniform vec2 uCenter;   // complex number at the middle of the plane
uniform vec2 uPlane;    // middle of the plane in world xy
uniform float uScale;   // complex units per world unit
uniform float uJulia;
uniform vec2 uC;
uniform float uIter;
uniform vec3 uInside;
uniform vec3 uPaper;
uniform float uOpacity;
varying vec2 vPlan;
${ramp}
void main() {
  vec2 p = uCenter + (vPlan - uPlane) * uScale;
  vec2 z = uJulia > 0.5 ? p : vec2(0.0);
  vec2 c = uJulia > 0.5 ? uC : p;
  float n = 0.0;
  float r2 = 0.0;
  for (int i = 0; i < 5000; i++) {
    if (float(i) >= uIter) break;
    z = vec2(z.x * z.x - z.y * z.y, 2.0 * z.x * z.y) + c;
    r2 = dot(z, z);
    if (r2 > 1024.0) break;
    n += 1.0;
  }
  if (n >= uIter) {
    gl_FragColor = vec4(uInside, uOpacity);
    return;
  }
  float s = n + 1.0 - log2(max(1.0, log2(r2) * 0.5));
  float t = clamp(log(1.0 + s) / log(1.0 + min(uIter, 400.0)), 0.0, 1.0);
  vec3 col = mix(uPaper, ramp(fract(t * 1.6 + 0.05)), smoothstep(0.08, 0.5, t));
  gl_FragColor = vec4(col, uOpacity);
}
`;

export const boxVertex = /* glsl */ `
varying vec3 vWorld;
void main() {
  vec4 world = modelMatrix * vec4(position, 1.0);
  vWorld = world.xyz;
  gl_Position = projectionMatrix * viewMatrix * world;
}
`;

/** The power-n Mandelbulb (White and Nylander), ray-marched by its distance estimate. */
export const bulbFragment = /* glsl */ `
uniform mat4 uToLocal;
uniform float uPower;
uniform float uIter;
uniform float uHalf;
uniform vec3 uTint;
uniform vec3 uRim;
uniform float uDark;
varying vec3 vWorld;
${studio}
${ramp}
float de(vec3 p, out float trap) {
  vec3 z = p;
  float dr = 1.0;
  float r = 0.0;
  trap = 1e9;
  for (int i = 0; i < 64; i++) {
    if (float(i) >= uIter) break;
    r = length(z);
    if (r > 2.0) break;
    float theta = acos(clamp(z.z / max(r, 1e-9), -1.0, 1.0)) * uPower;
    float phi = atan(z.y, z.x) * uPower;
    dr = pow(r, uPower - 1.0) * uPower * dr + 1.0;
    z = pow(r, uPower) * vec3(sin(theta) * cos(phi), sin(theta) * sin(phi), cos(theta)) + p;
    trap = min(trap, dot(z, z));
  }
  return 0.5 * log(max(r, 1e-9)) * r / dr;
}
vec2 hitBox(vec3 ro, vec3 rd) {
  vec3 inv = 1.0 / rd;
  vec3 a = (vec3(-uHalf) - ro) * inv;
  vec3 b = (vec3(uHalf) - ro) * inv;
  vec3 lo = min(a, b);
  vec3 hi = max(a, b);
  return vec2(max(max(lo.x, lo.y), lo.z), min(min(hi.x, hi.y), hi.z));
}
void main() {
  vec3 ro = (uToLocal * vec4(cameraPosition, 1.0)).xyz;
  vec3 rd = normalize((uToLocal * vec4(vWorld, 1.0)).xyz - ro);
  vec2 span = hitBox(ro, rd);
  float t = max(span.x, 0.0);
  float trap = 0.0;
  bool hit = false;
  for (int i = 0; i < 220; i++) {
    vec3 p = ro + rd * t;
    float d = de(p, trap);
    if (d < 0.0006 * max(t, 0.2)) { hit = true; break; }
    t += d * 0.9;
    if (t > span.y) break;
  }
  if (!hit) discard;
  vec3 p = ro + rd * t;
  float e = 0.0005 * max(t, 0.2);
  float tmp;
  vec3 n = normalize(vec3(
    de(p + vec3(e, 0, 0), tmp) - de(p - vec3(e, 0, 0), tmp),
    de(p + vec3(0, e, 0), tmp) - de(p - vec3(0, e, 0), tmp),
    de(p + vec3(0, 0, e), tmp) - de(p - vec3(0, 0, e), tmp)));
  vec3 base = mix(uTint, ramp(clamp(sqrt(trap) * 0.6, 0.0, 1.0)), 0.75);
  float key = keyLight(n);
  float spec = studioLight(reflect(rd, n));
  vec3 col = base * (0.35 + 0.65 * key) + spec * 0.18;
  col = mix(col, uRim, pow(1.0 - abs(dot(n, -rd)), 3.0) * 0.2);
  gl_FragColor = vec4(col, 1.0);
}
`;
