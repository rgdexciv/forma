// The block's shadow on the table. The solid is flattened along the light onto
// z = 0 into a small texture, blurred in two passes and laid on the ground.
// Glass does not block light, it gathers it: the shadow is tinted, with a bright
// core on paper and a soft glow in the dark.

export const flattenVertex = /* glsl */ `
uniform vec2 uLight;   // ground offset per unit of height
uniform vec4 uArea;    // centre xy, half size zw
uniform float uTop;
varying float vWeight;
void main() {
  vec4 world = modelMatrix * vec4(position, 1.0);
  vec2 g = world.xy + uLight * world.z;
  vWeight = mix(1.0, 0.35, clamp(world.z / max(uTop, 1e-4), 0.0, 1.0));
  gl_Position = vec4((g - uArea.xy) / uArea.zw, 0.0, 1.0);
}
`;
export const flattenFragment = /* glsl */ `
varying float vWeight;
void main() { gl_FragColor = vec4(vWeight); }
`;

export const blurVertex = /* glsl */ `
varying vec2 vUv;
void main() { vUv = position.xy * 0.5 + 0.5; gl_Position = vec4(position.xy, 0.0, 1.0); }
`;
export const blurFragment = /* glsl */ `
uniform sampler2D uMap;
uniform vec2 uStep;
varying vec2 vUv;
void main() {
  float s = texture2D(uMap, vUv).r * 0.1964;
  s += (texture2D(uMap, vUv + uStep * 1.411).r + texture2D(uMap, vUv - uStep * 1.411).r) * 0.2969;
  s += (texture2D(uMap, vUv + uStep * 3.294).r + texture2D(uMap, vUv - uStep * 3.294).r) * 0.0944;
  s += (texture2D(uMap, vUv + uStep * 5.176).r + texture2D(uMap, vUv - uStep * 5.176).r) * 0.0104;
  gl_FragColor = vec4(s);
}
`;

export const tableVertex = /* glsl */ `
varying vec2 vUv;
void main() { vUv = uv; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }
`;
export const tableFragment = /* glsl */ `
uniform sampler2D uMap;
uniform vec3 uShade;
uniform vec3 uCore;
uniform float uOpacity;
uniform float uDark;
varying vec2 vUv;
void main() {
  float s = texture2D(uMap, vUv).r;
  vec2 rim = smoothstep(vec2(0.0), vec2(0.08), vUv) * (1.0 - smoothstep(vec2(0.92), vec2(1.0), vUv));
  s *= rim.x * rim.y;
  float core = smoothstep(0.35, 0.95, s);
  vec3 col = mix(uShade, uCore, core * mix(0.35, 0.9, uDark));
  gl_FragColor = vec4(col, s * uOpacity);
}
`;
