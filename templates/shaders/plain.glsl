uniform vec3 tint_color = vec3(0.2, 0.6, 1.0);
uniform float speed = 2.0;
uniform float strength = 0.6;

void dressSurface(inout Dress dress) {
    float wave = 0.5 + 0.5 * sin(dress.place.y * 6.0 - dress.time * speed);
    dress.color = mix(dress.color, tint_color, strength);
    dress.glow = tint_color * wave * strength;
}
