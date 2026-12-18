package com.grupo1.manualamason.modelo;

/**
 * Capítulo del manual. Guarda las claves de sus textos, no los textos, para que cambien con el idioma.
 *
 * @author Grupo 1
 */
public final class Capitulo {

    private final long id;
    private final String claveTitulo;
    private final String claveDescripcion;
    private final int apartados;
    private final String claveImagen;

    public Capitulo(long id, String claveTitulo, String claveDescripcion, int apartados, String claveImagen) {
        this.id = id;
        this.claveTitulo = claveTitulo;
        this.claveDescripcion = claveDescripcion;
        this.apartados = apartados;
        this.claveImagen = claveImagen;
    }

    public long getId() {
        return id;
    }

    public String getClaveTitulo() {
        return claveTitulo;
    }

    public String getClaveDescripcion() {
        return claveDescripcion;
    }

    public int getApartados() {
        return apartados;
    }

    /** Primera captura del capítulo, o {@code null} si no tiene ninguna. */
    public String getClaveImagen() {
        return claveImagen;
    }
}
