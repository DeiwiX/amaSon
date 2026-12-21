package com.grupo1.manualamason.modelo;

/**
 * Apartado de un capítulo. En la búsqueda lleva además su capítulo y el texto encontrado.
 *
 * @author Grupo 1
 */
public final class Seccion {

    private final long id;
    private final String claveTitulo;
    private final boolean provisional;
    private final String claveCapitulo;
    private final String extracto;

    public Seccion(long id, String claveTitulo, boolean provisional, String claveCapitulo, String extracto) {
        this.id = id;
        this.claveTitulo = claveTitulo;
        this.provisional = provisional;
        this.claveCapitulo = claveCapitulo;
        this.extracto = extracto;
    }

    public long getId() {
        return id;
    }

    public String getClaveTitulo() {
        return claveTitulo;
    }

    public boolean isProvisional() {
        return provisional;
    }

    /** Título del capítulo al que pertenece; {@code null} fuera de la búsqueda. */
    public String getClaveCapitulo() {
        return claveCapitulo;
    }

    /** Texto donde aparece lo buscado; {@code null} si coincide el título o fuera de la búsqueda. */
    public String getExtracto() {
        return extracto;
    }
}
