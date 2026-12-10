// Unit cubes: one instanced box each, with the edges inked from the face
// coordinates and the colour deepening layer by layer so a count can be read.

import { studio } from "./studio";

export const cubeVertex = /* glsl */ `
varying vec2 vFace;
varying vec3 vNormalWorld;
varying vec3 vWorld;
varying float vLayer;
void main() {
  vFace = uv;
  vec4 centre = instanceMatrix * vec4(0.0, 0.0, 0.0, 1.0);
  vec4 world = modelMatrix * instanceMatrix * vec4(position, 1.0);
  vWorld = world.xyz;
  vLayer = centre.z;
  vNormalWorld = normalize(normal);
  gl_Position = projectionMatrix * viewMatrix * world;
}
`;

export const cubeFragment = /* glsl */ `
uniform vec3 uTint;
uniform vec3 uRim;
uniform vec3 uInk;
uniform float uUnit;
uniform float uDark;
varying vec2 vFace;
varying vec3 vNormalWorld;
varying vec3 vWorld;
varying float vLayer;
${studio}
void main() {
  vec3 n = normalize(vNormalWorld);
  vec3 v = normalize(cameraPosition - vWorld);
  float odd = mod(floor(vLayer / uUnit), 2.0);
  vec3 col = mix(uTint, uRim, mix(0.28, 0.1, uDark) + 0.14 * odd * (1.0 - uDark)) * (0.64 + 0.46 * keyLight(n));
  col = mix(col, uRim, 0.22 * studioLight(reflect(-v, n)));
  vec2 e = min(vFace, 1.0 - vFace) / fwidth(vFace);
  float line = 1.0 - smoothstep(0.4, 1.4, min(e.x, e.y));
  vec2 bevel = min(vFace, 1.0 - vFace);
  col = mix(col, uRim, (1.0 - smoothstep(0.0, 0.09, min(bevel.x, bevel.y))) * 0.3);
  col = mix(col, uInk, line * mix(0.5, 0.35, uDark));
  gl_FragColor = vec4(col, 1.0);
}
`;
