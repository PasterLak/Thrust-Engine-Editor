uniform float eaten = 0.5;
uniform float size = 3.0;
uniform vec3 steel_color = vec3(0.62, 0.64, 0.66);

void dressSurface(inout Dress dress) {
    vec2 p = (dress.place.xy + dress.place.zz * 0.7) * size;
    float spots = fbm(p) + 0.35 * fbm(p * 4.0) - dress.normal.y * 0.12;
    float amount = ramp(1.0 - eaten, 1.06 - eaten, spots);
    vec3 brown = mix(vec3(0.16, 0.045, 0.015), vec3(0.34, 0.13, 0.04), valueNoise(p * 7.0));
    dress.color = mix(steel_color, brown, amount);
    dress.metal = 1.0 - amount;
    dress.roughness = mix(0.22, 0.95, amount);
}
