package com.grupo1.manualamason.datos;

import android.content.Context;
import android.content.res.Configuration;
import android.content.res.Resources;
import android.content.res.XmlResourceParser;
import android.database.sqlite.SQLiteDatabase;
import android.database.sqlite.SQLiteStatement;
import android.graphics.BitmapFactory;

import com.grupo1.manualamason.R;

import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.ArrayList;
import java.util.Locale;

/**
 * Llena la base de datos con los contenidos de fábrica: recorre {@code res/xml/manual.xml},
 * copia cada texto de strings.xml en todos los idiomas y cada imagen de drawable-nodpi.
 *
 * @author Grupo 1
 */
final class Cargador {

    /** Idiomas del manual, en el orden en que se ofrecen. */
    private static final String[] IDIOMAS = {"es", "en"};
    private static final String MIME_JPEG = "image/jpeg";

    private final Resources recursos;
    private final ArrayList<String> codigos = new ArrayList<>();
    private final ArrayList<Resources> recursosPorIdioma = new ArrayList<>();

    private SQLiteStatement insertarTexto;
    private SQLiteStatement insertarImagen;
    private SQLiteStatement insertarCapitulo;
    private SQLiteStatement insertarSeccion;
    private SQLiteStatement insertarBloque;

    Cargador(Context contexto) {
        recursos = contexto.getResources();
        for (String codigo : IDIOMAS) {
            Configuration configuracion = new Configuration(recursos.getConfiguration());
            configuracion.setLocale(Locale.forLanguageTag(codigo));
            codigos.add(codigo);
            recursosPorIdioma.add(contexto.createConfigurationContext(configuracion).getResources());
        }
    }

    /** Carga todo en una sola transacción: o entra completo o no entra nada. */
    void cargar(SQLiteDatabase db) throws IOException, XmlPullParserException {
        db.beginTransaction();
        try {
            prepararSentencias(db);
            cargarIdiomas(db);
            recorrerManual();
            db.setTransactionSuccessful();
        } finally {
            db.endTransaction();
        }
    }

    private void prepararSentencias(SQLiteDatabase db) {
        insertarTexto = db.compileStatement(
                "INSERT OR IGNORE INTO texto (clave, idioma, pantalla, valor) VALUES (?, ?, ?, ?)");
        insertarImagen = db.compileStatement(
                "INSERT INTO imagen (clave, pantalla, datos, mime, ancho, alto, clave_alt) VALUES (?, ?, ?, ?, ?, ?, ?)");
        insertarCapitulo = db.compileStatement(
                "INSERT INTO capitulo (orden, clave_titulo, clave_descripcion) VALUES (?, ?, ?)");
        insertarSeccion = db.compileStatement(
                "INSERT INTO seccion (capitulo_id, orden, clave_titulo, provisional) VALUES (?, ?, ?, ?)");
        insertarBloque = db.compileStatement(
                "INSERT INTO bloque (seccion_id, orden, tipo, clave_texto, clave_texto2, clave_texto3, clave_imagen)"
                        + " VALUES (?, ?, ?, ?, ?, ?, ?)");
    }

    private void cargarIdiomas(SQLiteDatabase db) {
        SQLiteStatement insertarIdioma = db.compileStatement(
                "INSERT INTO idioma (codigo, nombre, orden) VALUES (?, ?, ?)");
        for (int i = 0; i < codigos.size(); i++) {
            insertarIdioma.bindString(1, codigos.get(i));
            insertarIdioma.bindString(2, recursosPorIdioma.get(i).getString(R.string.idioma_nombre));
            insertarIdioma.bindLong(3, i);
            insertarIdioma.executeInsert();
        }
    }

    private void recorrerManual() throws IOException, XmlPullParserException {
        long capituloId = 0;
        long seccionId = 0;
        int ordenCapitulo = 0;
        int ordenSeccion = 0;
        int ordenBloque = 0;
        try (XmlResourceParser xml = recursos.getXml(R.xml.manual)) {
            for (int evento = xml.getEventType(); evento != XmlPullParser.END_DOCUMENT; evento = xml.next()) {
                if (evento != XmlPullParser.START_TAG) {
                    continue;
                }
                String etiqueta = xml.getName();
                switch (etiqueta) {
                    case "texto":
                        guardarTexto(recurso(xml, "valor"), xml.getAttributeValue(null, "pantalla"));
                        break;
                    case "imagen":
                        guardarImagen(xml);
                        break;
                    case "capitulo":
                        capituloId = guardarCapitulo(xml, ++ordenCapitulo);
                        ordenSeccion = 0;
                        break;
                    case "seccion":
                        seccionId = guardarSeccion(xml, capituloId, ++ordenSeccion);
                        ordenBloque = 0;
                        break;
                    case "bloque":
                        guardarBloque(xml, seccionId, ++ordenBloque);
                        break;
                    default:
                        break;
                }
            }
        }
    }

    private long guardarCapitulo(XmlResourceParser xml, int orden) {
        int titulo = recurso(xml, "titulo");
        int descripcion = recurso(xml, "descripcion");
        String pantalla = pantallaDe(titulo);
        guardarTexto(titulo, pantalla);
        guardarTexto(descripcion, pantalla);
        insertarCapitulo.bindLong(1, orden);
        insertarCapitulo.bindString(2, recursos.getResourceEntryName(titulo));
        insertarCapitulo.bindString(3, recursos.getResourceEntryName(descripcion));
        return insertarCapitulo.executeInsert();
    }

    private long guardarSeccion(XmlResourceParser xml, long capituloId, int orden) {
        int titulo = recurso(xml, "titulo");
        guardarTexto(titulo, pantallaDe(titulo));
        insertarSeccion.bindLong(1, capituloId);
        insertarSeccion.bindLong(2, orden);
        insertarSeccion.bindString(3, recursos.getResourceEntryName(titulo));
        insertarSeccion.bindLong(4, xml.getAttributeBooleanValue(null, "provisional", false) ? 1 : 0);
        return insertarSeccion.executeInsert();
    }

    private void guardarBloque(XmlResourceParser xml, long seccionId, int orden) {
        insertarBloque.clearBindings();
        insertarBloque.bindLong(1, seccionId);
        insertarBloque.bindLong(2, orden);
        insertarBloque.bindString(3, xml.getAttributeValue(null, "tipo"));
        String[] atributos = {"texto", "texto2", "texto3"};
        for (int i = 0; i < atributos.length; i++) {
            int id = recurso(xml, atributos[i]);
            if (id != 0) {
                String clave = recursos.getResourceEntryName(id);
                guardarTexto(id, pantallaDe(id));
                insertarBloque.bindString(4 + i, clave);
            }
        }
        int imagen = recurso(xml, "imagen");
        if (imagen != 0) {
            insertarBloque.bindString(7, recursos.getResourceEntryName(imagen));
        }
        insertarBloque.executeInsert();
    }

    private void guardarImagen(XmlResourceParser xml) throws IOException {
        int datos = recurso(xml, "datos");
        int alternativo = recurso(xml, "alt");
        String pantalla = xml.getAttributeValue(null, "pantalla");
        byte[] bytes = leer(recursos.openRawResource(datos));
        BitmapFactory.Options medidas = new BitmapFactory.Options();
        medidas.inJustDecodeBounds = true;
        BitmapFactory.decodeByteArray(bytes, 0, bytes.length, medidas);
        guardarTexto(alternativo, pantalla);
        insertarImagen.bindString(1, recursos.getResourceEntryName(datos));
        insertarImagen.bindString(2, pantalla);
        insertarImagen.bindBlob(3, bytes);
        insertarImagen.bindString(4, MIME_JPEG);
        insertarImagen.bindLong(5, medidas.outWidth);
        insertarImagen.bindLong(6, medidas.outHeight);
        insertarImagen.bindString(7, recursos.getResourceEntryName(alternativo));
        insertarImagen.executeInsert();
    }

    /** Guarda un texto de strings.xml en todos los idiomas. */
    private void guardarTexto(int id, String pantalla) {
        String clave = recursos.getResourceEntryName(id);
        for (int i = 0; i < codigos.size(); i++) {
            insertarTexto.bindString(1, clave);
            insertarTexto.bindString(2, codigos.get(i));
            insertarTexto.bindString(3, pantalla);
            insertarTexto.bindString(4, recursosPorIdioma.get(i).getString(id));
            insertarTexto.executeInsert();
        }
    }

    /** Pantalla a la que pertenece una clave: lo que va antes del primer guion bajo (s0203_b04 → s0203). */
    private String pantallaDe(int id) {
        String clave = recursos.getResourceEntryName(id);
        int guion = clave.indexOf('_');
        return guion > 0 ? clave.substring(0, guion) : clave;
    }

    private static int recurso(XmlResourceParser xml, String atributo) {
        return xml.getAttributeResourceValue(null, atributo, 0);
    }

    private static byte[] leer(InputStream entrada) throws IOException {
        try (InputStream origen = entrada; ByteArrayOutputStream salida = new ByteArrayOutputStream()) {
            byte[] trozo = new byte[16 * 1024];
            for (int leidos = origen.read(trozo); leidos != -1; leidos = origen.read(trozo)) {
                salida.write(trozo, 0, leidos);
            }
            return salida.toByteArray();
        }
    }
}
