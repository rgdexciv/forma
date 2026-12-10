// Flow particles drawn as comets. Recent positions live in a float texture, one
// column per particle and one row per moment; each instance is a ribbon that
// reads its own column, thins out toward the past and fades. Colour and width
// rise with speed.

import { studio } from "./studio";

export const trailVertex = /* glsl */ `
uniform highp sampler2D uTrail;  // xyz position, w speed
uniform float uHead;       // row written last
uniform float uRows;
uniform float uMax;
uniform float uWidth;
uniform vec2 uResolution;
varying float vSpeed;
varying float vAge;
varying float vAcross;

vec4 at(float back) {
  float row = mod(uHead - back + uRows, uRows);
  return texelFetch(uTrail, ivec2(gl_InstanceID, int(row + 0.5)), 0);
}

void main() {
  // position.x is the step back in time, position.y the side of the ribbon.
  float back = position.x;
  vec4 here = at(back);
  vec4 before = at(max(back - 1.0, 0.0));
  vec4 after = at(min(back + 1.0, uRows - 1.0));
  vec4 c = projectionMatrix * modelViewMatrix * vec4(here.xyz, 1.0);
  vec4 p = projectionMatrix * modelViewMatrix * vec4(before.xyz, 1.0);
  vec4 q = projectionMatrix * modelViewMatrix * vec4(after.xyz, 1.0);
  vec2 d = (p.xy / p.w - q.xy / q.w) * uResolution;
  float len = length(d);
  d = len > 1e-4 ? d / len : vec2(1.0, 0.0);
  vAge = back / (uRows - 1.0);
  vSpeed = clamp(at(0.0).w / max(uMax, 1e-6), 0.0, 1.0);
  float w = uWidth * (0.7 + 0.6 * vSpeed) * mix(1.0, 0.25, vAge);
  c.xy += vec2(-d.y, d.x) * position.y * w / uResolution * c.w;
  vAcross = position.y;
  gl_Position = c;
}
`;

export const trailFragment = /* glsl */ `
uniform vec3 uSlow;
uniform vec3 uFast;
uniform float uOpacity;
varying float vSpeed;
varying float vAge;
varying float vAcross;
void main() {
  float a = (1.0 - smoothstep(0.35, 1.0, abs(vAcross))) * pow(1.0 - vAge, 1.5);
  vec3 col = mix(uSlow, uFast, smoothstep(0.08, 0.85, vSpeed));
  gl_FragColor = vec4(col, a * uOpacity * (0.55 + 0.45 * vSpeed));
}
`;

// Lattice arrows: small lathe-turned darts, one instance per sample.
export const dartVertex = /* glsl */ `
attribute float aMag;
varying float vMag;
varying vec3 vNormalWorld;
varying vec3 vWorld;
void main() {
  vMag = aMag;
  vec4 world = modelMatrix * instanceMatrix * vec4(position, 1.0);
  vWorld = world.xyz;
  vNormalWorld = normalize(mat3(instanceMatrix) * normal);
  gl_Position = projectionMatrix * viewMatrix * world;
}
`;

export const dartFragment = /* glsl */ `
uniform vec3 uSlow;
uniform vec3 uFast;
uniform float uOpacity;
varying float vMag;
varying vec3 vNormalWorld;
varying vec3 vWorld;
${studio}
void main() {
  vec3 n = normalize(vNormalWorld);
  vec3 col = mix(uSlow, uFast, vMag) * (0.62 + 0.5 * keyLight(n));
  col += vec3(0.16) * studioLight(reflect(-normalize(cameraPosition - vWorld), n));
  gl_FragColor = vec4(col, uOpacity * (0.35 + 0.65 * vMag));
}
`;
