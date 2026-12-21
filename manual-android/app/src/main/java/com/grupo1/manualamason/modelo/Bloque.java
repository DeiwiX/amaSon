package com.grupo1.manualamason.modelo;

/**
 * Bloque de un apartado: un párrafo, un paso, una figura, una fila de tabla, una pregunta…
 * Hasta tres textos (columnas de una tabla) y, si es una figura, la clave de su imagen y sus medidas.
 *
 * @author Grupo 1
 */
public final class Bloque {

    private final TipoBloque tipo;
    private final String claveTexto;
    private final String claveTexto2;
    private final String claveTexto3;
    private final String claveImagen;
    private final int ancho;
    private final int alto;
    private int numero;
    private boolean abierto;

    public Bloque(TipoBloque tipo, String claveTexto, String claveTexto2, String claveTexto3,
                  String claveImagen, int ancho, int alto) {
        this.tipo = tipo;
        this.claveTexto = claveTexto;
        this.claveTexto2 = claveTexto2;
        this.claveTexto3 = claveTexto3;
        this.claveImagen = claveImagen;
        this.ancho = ancho;
        this.alto = alto;
    }

    public TipoBloque getTipo() {
        return tipo;
    }

    public String getClaveTexto() {
        return claveTexto;
    }

    public String getClaveTexto2() {
        return claveTexto2;
    }

    public String getClaveTexto3() {
        return claveTexto3;
    }

    public String getClaveImagen() {
        return claveImagen;
    }

    public int getAncho() {
        return ancho;
    }

    public int getAlto() {
        return alto;
    }

    /** Número del paso dentro de su lista; lo calcula el adaptador. */
    public int getNumero() {
        return numero;
    }

    public void setNumero(int numero) {
        this.numero = numero;
    }

    /** Si una pregunta frecuente enseña su respuesta. */
    public boolean isAbierto() {
        return abierto;
    }

    public void setAbierto(boolean abierto) {
        this.abierto = abierto;
    }
}
