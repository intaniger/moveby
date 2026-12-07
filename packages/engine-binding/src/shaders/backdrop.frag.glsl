// ── Sky image — fragment shader ───────────────────────────────────────────────

precision mediump float;

uniform sampler2D u_image; // premultiplied RGBA, so a transparent texel adds no colour to its neighbours

#ifdef LIGHTS
// The sky colour of the frame (`sky_r, sky_g, sky_b` of the scene). This sky pass takes that one uniform
// and not light.glsl: no light reaches the sky, so it spends none of the light's uniform vectors.
uniform vec4 u_sky;
#endif

varying vec2 v_uv;

void main() {
  gl_FragColor = texture2D(u_image, v_uv); // premultiplied: the blend is ONE, ONE_MINUS_SRC_ALPHA
#ifdef LIGHTS
  // A lit scene: the image's colour takes the sky colour. Premultiplied stays premultiplied: the colour
  // scales, the coverage does not.
  gl_FragColor.rgb *= u_sky.rgb;
#endif
}
