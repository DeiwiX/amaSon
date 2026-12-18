package com.grupo1.manualamason.ui;

import android.os.Bundle;
import android.view.Menu;
import android.view.MenuItem;
import android.view.View;

import androidx.activity.EdgeToEdge;
import androidx.annotation.NonNull;
import androidx.appcompat.app.ActionBar;
import androidx.appcompat.app.AppCompatActivity;
import androidx.core.graphics.Insets;
import androidx.core.view.ViewCompat;
import androidx.core.view.WindowInsetsCompat;

import com.google.android.material.appbar.MaterialToolbar;
import com.grupo1.manualamason.R;
import com.grupo1.manualamason.datos.Repositorio;
import com.grupo1.manualamason.datos.Textos;

/**
 * Base de todas las pantallas: barra superior, botón de idioma y redibujado automático cuando
 * cambia el idioma.
 *
 * @author Grupo 1
 */
public abstract class BaseActivity extends AppCompatActivity {

    private static final int BORDES = WindowInsetsCompat.Type.systemBars() | WindowInsetsCompat.Type.displayCutout();

    protected Repositorio repositorio;
    protected Textos textos;
    private int versionMostrada = -1;

    @Override
    protected void onCreate(Bundle estado) {
        EdgeToEdge.enable(this);
        super.onCreate(estado);
        repositorio = Repositorio.de(this);
        textos = repositorio.textos();
    }

    @Override
    protected void onResume() {
        super.onResume();
        repositorio.iniciar(this::actualizarSiCambio);
    }

    /** Pinta la pantalla con los textos e imágenes actuales de la base de datos. */
    protected abstract void mostrar();

    /** Vuelve a pintar solo si algo ha cambiado desde la última vez. */
    protected final void actualizarSiCambio() {
        int actual = repositorio.version();
        if (actual != versionMostrada) {
            versionMostrada = actual;
            invalidateOptionsMenu();
            mostrar();
        }
    }

    /** Pone la barra superior, con flecha de volver si no es la primera pantalla, y la separa de la barra de estado. */
    protected void prepararBarra(MaterialToolbar barra, boolean volver) {
        setSupportActionBar(barra);
        ActionBar accion = getSupportActionBar();
        if (accion != null && volver) {
            accion.setDisplayHomeAsUpEnabled(true);
        }
        ViewCompat.setOnApplyWindowInsetsListener(barra, (vista, margenes) -> {
            Insets bordes = margenes.getInsets(BORDES);
            vista.setPadding(bordes.left, bordes.top, bordes.right, 0);
            return margenes;
        });
    }

    /** Deja hueco abajo para la barra de navegación del sistema, sin perder el relleno que ya tenía la vista. */
    protected void separarDelBorde(View vista) {
        int izquierda = vista.getPaddingLeft();
        int derecha = vista.getPaddingRight();
        int abajo = vista.getPaddingBottom();
        ViewCompat.setOnApplyWindowInsetsListener(vista, (v, margenes) -> {
            Insets bordes = margenes.getInsets(BORDES);
            v.setPadding(izquierda + bordes.left, v.getPaddingTop(), derecha + bordes.right, abajo + bordes.bottom);
            return margenes;
        });
    }

    /** Pone el título de la barra y su descripción para los lectores de pantalla. */
    protected void ponerTitulo(MaterialToolbar barra, String titulo) {
        barra.setTitle(titulo);
        barra.setNavigationContentDescription(textos.t("comun_volver"));
    }

    @Override
    public boolean onCreateOptionsMenu(Menu menu) {
        getMenuInflater().inflate(R.menu.menu_comun, menu);
        MenuItem idioma = menu.findItem(R.id.accionIdioma);
        String siguiente = repositorio.nombreSiguienteIdioma();
        idioma.setVisible(siguiente != null);
        idioma.setTitle(siguiente);
        return true;
    }

    @Override
    public boolean onOptionsItemSelected(@NonNull MenuItem opcion) {
        int id = opcion.getItemId();
        if (id == android.R.id.home) {
            getOnBackPressedDispatcher().onBackPressed();
            return true;
        }
        if (id == R.id.accionIdioma) {
            repositorio.cambiarIdioma(this::actualizarSiCambio);
            return true;
        }
        return super.onOptionsItemSelected(opcion);
    }
}
