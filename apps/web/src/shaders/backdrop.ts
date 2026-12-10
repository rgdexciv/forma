// The studio sweep behind the drawing: the paper colour, with a pool of light
// under the model and a slow fall-off to the corners. A little noise keeps the
// gradient from banding on 8-bit screens.

export const backdropVertex = /* glsl */ `
varying vec2 vUv;
void main() {
  vUv = position.xy * 0.5 + 0.5;
  gl_Position = vec4(position.xy, 1.0, 1.0);
}
`;

export const backdropFragment = /* glsl */ `
uniform vec3 uPaper;
uniform vec3 uPool;
uniform vec3 uEdge;
uniform vec2 uCentre;
uniform float uAspect;
varying vec2 vUv;
float hash(vec2 p) {
  return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453);
}
void main() {
  vec2 d = (vUv - uCentre) * vec2(uAspect * 0.78, 1.0);
  float r = length(d);
  vec3 c = mix(uPool, uPaper, smoothstep(0.02, 0.6, r));
  c = mix(c, uEdge, smoothstep(0.42, 1.3, r));
  c += (hash(gl_FragCoord.xy) - 0.5) / 180.0;
  gl_FragColor = vec4(c, 1.0);
}
`;
