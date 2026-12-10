// The solid, as a block of optical glass.
//
// Front faces bend what lies behind them: the stage first draws the table (the
// backdrop, grid, shadow and far edges) to a texture, and each fragment follows
// its refracted ray through the block and reads that texture where the ray comes
// out. Red, green and blue bend by slightly different amounts, so lines seen
// through a steep face fringe into colour as they do through a real prism.
// Soft boxes reflect off the surface, strongest at grazing angles (Fresnel).
// `uStyle` blends to an opaque clay block or a bare x-ray shell, and `uSelect`
// adds the amber rim of a selection.

import { studio } from "./studio";

export const glassVertex = /* glsl */ `
varying vec3 vNormalView;
varying vec3 vNormalWorld;
varying vec3 vView;
varying vec3 vWorld;
void main() {
  vec4 world = modelMatrix * vec4(position, 1.0);
  vec4 mv = viewMatrix * world;
  vWorld = world.xyz;
  vNormalView = normalMatrix * normal;
  vNormalWorld = normalize(mat3(modelMatrix) * normal);
  vView = -mv.xyz;
  gl_Position = projectionMatrix * mv;
}
`;

export const glassFragment = /* glsl */ `
uniform mat4 projectionMatrix;
uniform sampler2D uBehind;
uniform vec2 uBuffer;    // drawing buffer size in pixels
uniform vec3 uTint;
uniform vec3 uRim;
uniform vec3 uGlow;
uniform vec3 uPaper;
uniform vec3 uClay;
uniform float uOpacity;
uniform float uSelect;
uniform float uBack;     // 1 when drawing the far side
uniform float uBend;     // how far light travels inside, world units; 0 turns refraction off
uniform float uDark;
uniform float uTop;      // height of the block, for the glow that rises through it
uniform vec3 uStyle;     // weights: glass, clay, x-ray
uniform vec3 uRound;     // centre of the block on the table; z is 1 when its wall is round
uniform float uRoom;     // distance to the lamps, world units
varying vec3 vNormalView;
varying vec3 vNormalWorld;
varying vec3 vView;
varying vec3 vWorld;
${studio}

vec2 exitPoint(vec3 p, vec3 v, vec3 n, float eta) {
  vec3 r = refract(-v, n, eta);
  vec4 c = projectionMatrix * vec4(p + r * uBend, 1.0);
  return c.xy / c.w * 0.5 + 0.5;
}

void main() {
  vec3 v = normalize(vView);
  vec3 n = normalize(vNormalView);
  vec3 nw = normalize(vNormalWorld);
  if (uRound.z > 0.5 && abs(nw.z) < 0.5) {
    // The wall of a cylinder is drawn in flats but lit and bent as a true curve.
    nw = vec3(normalize(vWorld.xy - uRound.xy), 0.0);
    n = normalize(mat3(viewMatrix) * nw);
  }
  if (dot(n, v) < 0.0) { n = -n; nw = -nw; }
  float facing = clamp(dot(n, v), 0.0, 1.0);
  float fres = 0.04 + 0.96 * pow(1.0 - facing, 5.0);
  float grazing = pow(1.0 - facing, 2.2);
  vec3 viewWorld = normalize(cameraPosition - vWorld);
  vec3 bounce = reflect(-viewWorld, nw);
  // The lamps stand close by, so each point of a face sees them at its own angle.
  float light = studioLight(normalize(bounce * uRoom + vWorld - vec3(uRound.xy, 0.5 * uTop)));
  float key = keyLight(nw);
  float rise = clamp(vWorld.z / max(uTop, 1e-4), 0.0, 1.0);

  if (uBack > 0.5) {
    // Far faces only whisper: a cool sheen that gives the block an inside.
    vec3 c = mix(uTint, uRim, 0.35 + 0.4 * grazing);
    float a = (0.05 + 0.16 * grazing + 0.05 * key) * uOpacity * 4.0;
    a *= uStyle.x + 0.5 * uStyle.z;
    gl_FragColor = vec4(mix(c, uGlow, uSelect * 0.5), clamp(a + uSelect * 0.05, 0.0, 1.0));
    return;
  }

  // Glass.
  vec3 glass;
  float glassA;
  if (uBend > 0.0) {
    vec3 p = -vView;
    vec2 here = gl_FragCoord.xy / uBuffer;
    vec2 ur = exitPoint(p, v, n, 1.0 / 1.30);
    vec2 ug = exitPoint(p, v, n, 1.0 / 1.325);
    vec2 ub = exitPoint(p, v, n, 1.0 / 1.35);
    vec3 through = vec3(texture2D(uBehind, ur).r, texture2D(uBehind, ug).g, texture2D(uBehind, ub).b);
    vec3 straight = texture2D(uBehind, here).rgb;
    // Rays that leave the frame have nothing to show: fall back to the straight view.
    vec2 inside = smoothstep(vec2(0.0), vec2(0.03), ug) * (1.0 - smoothstep(vec2(0.97), vec2(1.0), ug));
    through = mix(straight, through, inside.x * inside.y);
    float depth = clamp(uOpacity * 2.6, 0.0, 1.0) * (0.62 + 0.38 * (1.0 - facing));
    vec3 absorb = mix(vec3(1.0), uTint, depth * mix(0.62, 0.25, uDark));
    glass = through * absorb;
    // In the dark the block is lit from its own edges, like engraved acrylic.
    glass += uTint * uDark * (0.05 + 0.1 * key + 0.1 * pow(1.0 - rise, 2.0)) * clamp(uOpacity * 4.0, 0.0, 1.0);
    glassA = 1.0;
  } else {
    glass = mix(uTint * (0.78 + 0.3 * key), uRim, grazing * 0.7);
    glassA = mix(uOpacity, min(1.0, uOpacity + 0.45), grazing);
  }
  // Bright boxes and the dark room between them: on paper it is the dark that draws the glass.
  float gloom = (1.0 - min(light, 1.0)) * (0.12 + 0.3 * grazing) * (1.0 - uDark);
  glass *= mix(vec3(1.0), uTint * 0.9, gloom);
  float shine = light * (0.3 + 0.7 * fres) * mix(0.95, 0.5, uDark) + fres * mix(0.2, 0.4, uDark);
  glass = mix(glass, uRim, clamp(shine, 0.0, 0.85));

  // Clay: a matte study model with a soft sheen and a shaded foot.
  vec3 clay = uClay * (0.56 + 0.5 * key) * (0.84 + 0.16 * smoothstep(0.0, 0.5, rise));
  clay = mix(clay, uRim, 0.16 * light + 0.14 * fres);

  // X-ray: almost nothing but the edges.
  vec3 xray = mix(uTint, uRim, grazing);
  float xrayA = 0.04 + 0.14 * grazing;

  float a = glassA * uStyle.x + uStyle.y + xrayA * uStyle.z;
  vec3 col = (glass * glassA * uStyle.x + clay * uStyle.y + xray * xrayA * uStyle.z) / max(a, 1e-4);
  col = mix(col, uGlow, uSelect * (0.14 + 0.6 * grazing));
  gl_FragColor = vec4(col, clamp(a + uSelect * 0.1, 0.0, 1.0));
}
`;

/** A thin translucent shell lit only at its rim: flux spheres and image ellipsoids. */
export const shellFragment = /* glsl */ `
uniform vec3 uTint;
uniform vec3 uRim;
uniform float uOpacity;
varying vec3 vNormalView;
varying vec3 vNormalWorld;
varying vec3 vView;
varying vec3 vWorld;
${studio}
void main() {
  vec3 v = normalize(vView);
  vec3 n = normalize(vNormalView);
  float facing = abs(dot(n, v));
  float edge = pow(1.0 - facing, 2.4);
  vec3 nw = normalize(vNormalWorld);
  float light = studioLight(reflect(-normalize(cameraPosition - vWorld), nw));
  vec3 col = mix(uTint, uRim, 0.35 * light);
  gl_FragColor = vec4(col, uOpacity * (0.05 + 0.95 * edge + 0.1 * light));
}
`;
