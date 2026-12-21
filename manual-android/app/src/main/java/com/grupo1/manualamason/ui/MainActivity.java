package com.grupo1.manualamason.ui;

import android.content.Intent;
import android.os.Bundle;
import android.view.Menu;
import android.view.MenuItem;
import android.view.View;
import android.widget.TextView;

import androidx.appcompat.widget.SearchView;
import androidx.recyclerview.widget.ConcatAdapter;
import androidx.recyclerview.widget.LinearLayoutManager;
import androidx.recyclerview.widget.RecyclerView;

import com.google.android.material.appbar.MaterialToolbar;
import com.grupo1.manualamason.R;
import com.grupo1.manualamason.databinding.ActivityListaBinding;
import com.grupo1.manualamason.modelo.Cabecera;
import com.grupo1.manualamason.modelo.Capitulo;
import com.grupo1.manualamason.modelo.Seccion;

/**
 * Inicio del manual: portada, lista de capítulos y buscador en todo el manual.
 *
 * @author Grupo 1
 */
public final class MainActivity extends BaseActivity {

    private static final String LOGOTIPO = "logotipo";
    private static final String ALT_LOGOTIPO = "comun_logotipo_alt";

    private MaterialToolbar barra;
    private RecyclerView lista;
    private View carga;
    private TextView textoCarga;

    private CabeceraAdapter portada;
    private CapituloAdapter capitulos;
    private CabeceraAdapter resumenBusqueda;
    private SeccionAdapter resultados;
    private ConcatAdapter inicio;
    private ConcatAdapter busqueda;

    @Override
    protected void onCreate(Bundle estado) {
        super.onCreate(estado);
        ActivityListaBinding binding = ActivityListaBinding.inflate(getLayoutInflater());
        setContentView(binding.getRoot());
        barra = binding.barra;
        lista = binding.lista;
        carga = binding.carga;
        textoCarga = binding.textoCarga;

        prepararBarra(barra, false);
        separarDelBorde(lista);
        textoCarga.setText(textos.t("comun_preparando"));

        portada = new CabeceraAdapter();
        capitulos = new CapituloAdapter(textos, this::abrirCapitulo);
        resumenBusqueda = new CabeceraAdapter();
        resultados = new SeccionAdapter(textos, this::abrirSeccion);
        inicio = new ConcatAdapter(portada, capitulos);
        busqueda = new ConcatAdapter(resumenBusqueda, resultados);
        lista.setLayoutManager(new LinearLayoutManager(this));
        lista.setAdapter(inicio);
    }

    @Override
    protected void mostrar() {
        ponerTitulo(barra, textos.t("app_nombre"));
        portada.mostrar(new Cabecera(LOGOTIPO, textos.t(ALT_LOGOTIPO), textos.t("inicio_titulo"),
                textos.t("inicio_subtitulo"), textos.t("inicio_version"), null));
        repositorio.capitulos(encontrados -> {
            carga.setVisibility(View.GONE);
            capitulos.actualizar(encontrados);
        });
        lista.setAdapter(inicio);
    }

    @Override
    public boolean onCreateOptionsMenu(Menu menu) {
        getMenuInflater().inflate(R.menu.menu_buscar, menu);
        MenuItem buscar = menu.findItem(R.id.accionBuscar);
        buscar.setTitle(textos.t("menu_buscar"));
        SearchView buscador = (SearchView) buscar.getActionView();
        if (buscador != null) {
            buscador.setQueryHint(textos.t("menu_buscar_pista"));
            buscador.setOnQueryTextListener(new SearchView.OnQueryTextListener() {
                @Override
                public boolean onQueryTextSubmit(String consulta) {
                    buscador.clearFocus();
                    return true;
                }

                @Override
                public boolean onQueryTextChange(String consulta) {
                    buscar(consulta);
                    return true;
                }
            });
        }
        return super.onCreateOptionsMenu(menu);
    }

    /** Busca en todo el manual mientras se escribe; con el buscador vacío vuelve a los capítulos. */
    private void buscar(String consulta) {
        if (consulta.trim().isEmpty()) {
            lista.setAdapter(inicio);
            return;
        }
        repositorio.buscar(consulta, encontrados -> {
            int total = encontrados.size();
            String clave = total == 0 ? "buscar_vacio" : total == 1 ? "buscar_resultado" : "buscar_resultados";
            resumenBusqueda.mostrar(new Cabecera(null, null, null,
                    textos.t(clave, "n", String.valueOf(total), "q", consulta.trim()), null, null));
            resultados.actualizar(encontrados);
            if (lista.getAdapter() != busqueda) {
                lista.setAdapter(busqueda);
            }
        });
    }

    private void abrirCapitulo(Capitulo capitulo) {
        Intent intento = new Intent(this, CapituloActivity.class);
        intento.putExtra(CapituloActivity.EXTRA_ID, capitulo.getId());
        intento.putExtra(CapituloActivity.EXTRA_TITULO, capitulo.getClaveTitulo());
        intento.putExtra(CapituloActivity.EXTRA_DESCRIPCION, capitulo.getClaveDescripcion());
        startActivity(intento);
    }

    private void abrirSeccion(Seccion seccion) {
        startActivity(SeccionActivity.intento(this, seccion, seccion.getClaveCapitulo()));
    }
}
