package com.grupo1.manualamason.datos;

import android.annotation.SuppressLint;
import android.content.res.Resources;
import android.database.Cursor;
import android.database.sqlite.SQLiteDatabase;

import java.util.HashMap;

/**
 * Textos del idioma elegido, leídos de la base de datos y guardados en memoria para no consultarla
 * en cada pantalla. Si falta un texto, se usa la copia de respaldo que lleva la app (strings.xml):
 * nunca se enseña una pantalla vacía.
 *
 * @author Grupo 1
 */
public final class Textos {

    private static final String IDIOMA_RESPALDO = "es";

    private final Resources recursos;
    private final String paquete;
    private volatile HashMap<String, String> valores = new HashMap<>();

    Textos(Resources recursos, String paquete) {
        this.recursos = recursos;
        this.paquete = paquete;
    }

    /** Vuelve a leer los textos: primero los de respaldo en español y encima los del idioma elegido. */
    void cargar(SQLiteDatabase db, String idioma) {
        HashMap<String, String> nuevos = new HashMap<>();
        leer(db, IDIOMA_RESPALDO, nuevos);
        if (!IDIOMA_RESPALDO.equals(idioma)) {
            leer(db, idioma, nuevos);
        }
        valores = nuevos;
    }

    /** Texto de una clave en el idioma elegido. */
    public String t(String clave) {
        if (clave == null) {
            return "";
        }
        String valor = valores.get(clave);
        return valor != null ? valor : respaldo(clave);
    }

    /**
     * Texto con marcadores entre llaves sustituidos. Los pares van seguidos: nombre, valor, nombre, valor…
     * Ejemplo: {@code t("inicio_apartados", "n", "3")} → «3 apartados».
     */
    public String t(String clave, String... pares) {
        String texto = t(clave);
        for (int i = 0; i + 1 < pares.length; i += 2) {
            texto = texto.replace("{" + pares[i] + "}", pares[i + 1]);
        }
        return texto;
    }

    private static void leer(SQLiteDatabase db, String idioma, HashMap<String, String> destino) {
        try (Cursor cursor = db.rawQuery("SELECT clave, valor FROM texto WHERE idioma = ?", new String[]{idioma})) {
            while (cursor.moveToNext()) {
                destino.put(cursor.getString(0), cursor.getString(1));
            }
        }
    }

    /** Copia de respaldo: el texto de strings.xml que lleva la app. Solo se usa si falta en la base de datos. */
    @SuppressLint("DiscouragedApi")
    private String respaldo(String clave) {
        int id = recursos.getIdentifier(clave, "string", paquete);
        return id != 0 ? recursos.getString(id) : clave;
    }
}
