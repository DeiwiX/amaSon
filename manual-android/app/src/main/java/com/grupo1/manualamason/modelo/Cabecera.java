package com.grupo1.manualamason.modelo;

/**
 * Datos ya traducidos de la cabecera de una lista: imagen opcional, título, subtítulo, detalle y etiqueta.
 * Los campos vacíos o {@code null} no se enseñan.
 *
 * @author Grupo 1
 */
public final class Cabecera {

    private final String claveImagen;
    private final String textoAlternativo;
    private final String titulo;
    private final String subtitulo;
    private final String detalle;
    private final String etiqueta;

    public Cabecera(String claveImagen, String textoAlternativo, String titulo, String subtitulo,
                    String detalle, String etiqueta) {
        this.claveImagen = claveImagen;
        this.textoAlternativo = textoAlternativo;
        this.titulo = titulo;
        this.subtitulo = subtitulo;
        this.detalle = detalle;
        this.etiqueta = etiqueta;
    }

    public String getClaveImagen() {
        return claveImagen;
    }

    public String getTextoAlternativo() {
        return textoAlternativo;
    }

    public String getTitulo() {
        return titulo;
    }

    public String getSubtitulo() {
        return subtitulo;
    }

    public String getDetalle() {
        return detalle;
    }

    public String getEtiqueta() {
        return etiqueta;
    }
}
