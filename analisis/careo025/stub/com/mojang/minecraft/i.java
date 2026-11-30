package com.mojang.minecraft;

/** Sustituto mudo de la pantalla de carga del jar: el generador solo la usa
 *  para informar del progreso, y la original llama a LWJGL (sin contexto GL). */
public final class i {
    public void a(String s) {}
    public void b(String s) {}
    public void a(int n) {}
}
