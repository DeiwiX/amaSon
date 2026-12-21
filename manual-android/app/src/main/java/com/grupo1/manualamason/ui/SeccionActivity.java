package com.grupo1.manualamason.ui;

import android.content.Context;
import android.content.Intent;
import android.os.Bundle;
import android.view.View;

import androidx.recyclerview.widget.ConcatAdapter;
import androidx.recyclerview.widget.LinearLayoutManager;
import androidx.recyclerview.widget.RecyclerView;

import com.google.android.material.appbar.MaterialToolbar;
import com.grupo1.manualamason.databinding.ActivityListaBinding;
import com.grupo1.manualamason.modelo.Bloque;
import com.grupo1.manualamason.modelo.Cabecera;
import com.grupo1.manualamason.modelo.Seccion;

/**
 * Apartado del manual: sus pasos, figuras, tablas y preguntas, dibujados a partir de la base de datos.
 *
 * @author Grupo 1
 */
public final class SeccionActivity extends BaseActivity {

    private static final String EXTRA_ID = "seccion_id";
    private static final String EXTRA_TITULO = "seccion_titulo";
    private static final String EXTRA_CAPITULO = "seccion_capitulo";
    private static final String EXTRA_PROVISIONAL = "seccion_provisional";

    private MaterialToolbar barra;
    private View carga;
    private CabeceraAdapter cabecera;
    private BloqueAdapter bloques;

    private long seccionId;
    private String claveTitulo;
    private String claveCapitulo;
    private boolean provisional;

    /** Intent para abrir un apartado; {@code claveCapitulo} es el título de su capítulo. */
    static Intent intento(Context contexto, Seccion seccion, String claveCapitulo) {
        Intent intento = new Intent(contexto, SeccionActivity.class);
        intento.putExtra(EXTRA_ID, seccion.getId());
        intento.putExtra(EXTRA_TITULO, seccion.getClaveTitulo());
        intento.putExtra(EXTRA_CAPITULO, claveCapitulo);
        intento.putExtra(EXTRA_PROVISIONAL, seccion.isProvisional());
        return intento;
    }

    @Override
    protected void onCreate(Bundle estado) {
        super.onCreate(estado);
        ActivityListaBinding binding = ActivityListaBinding.inflate(getLayoutInflater());
        setContentView(binding.getRoot());
        barra = binding.barra;
        carga = binding.carga;
        RecyclerView lista = binding.lista;

        Intent recibido = getIntent();
        seccionId = recibido.getLongExtra(EXTRA_ID, 0);
        claveTitulo = recibido.getStringExtra(EXTRA_TITULO);
        claveCapitulo = recibido.getStringExtra(EXTRA_CAPITULO);
        provisional = recibido.getBooleanExtra(EXTRA_PROVISIONAL, false);

        prepararBarra(barra, true);
        separarDelBorde(lista);
        cabecera = new CabeceraAdapter();
        bloques = new BloqueAdapter(textos, this::ampliarFigura);
        lista.setLayoutManager(new LinearLayoutManager(this));
        lista.setAdapter(new ConcatAdapter(cabecera, bloques));
    }

    @Override
    protected void mostrar() {
        String capitulo = textos.t(claveCapitulo);
        ponerTitulo(barra, capitulo);
        cabecera.mostrar(new Cabecera(null, null, textos.t(claveTitulo), null, capitulo,
                provisional ? textos.t("comun_provisional") : null));
        repositorio.bloques(seccionId, encontrados -> {
            carga.setVisibility(View.GONE);
            bloques.actualizar(encontrados);
        });
    }

    private void ampliarFigura(Bloque figura) {
        startActivity(ImagenActivity.intento(this, figura.getClaveImagen(), figura.getClaveTexto()));
    }
}
