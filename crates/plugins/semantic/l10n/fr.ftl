# French catalog of skwir-plugin-semantic, drafted by a model from en.ftl (ADR-139, step G): every message is a draft until reviewed.

# draft
semantic_contents = Indexer aussi ce que disent les textes

# draft
semantic_contents_all = Tout, jusqu’à { $size }

# draft
semantic_contents_description_first = Les recherches sémantiques trouvent aussi les documents par ce que dit leur texte.

# draft
semantic_contents_description_more = L’activer relit tous les documents. Ce que dit chacun est gardé dans le cache, dans la place laissée à l’index sémantique.

# draft
semantic_contents_first = Les premiers { $size }

# draft
semantic_contents_kib = Texte lu de chaque document

# draft
semantic_contents_kib_description_first = Quelle part du texte de chaque document les recherches sémantiques lisent.

# draft
semantic_contents_kib_description_more = Lire plus trouve ce qu’un long document dit plus loin, et prend plus de place. Un changement relit tous les documents.

# draft
semantic_fell_back = La copie de Skwir n’a pas pu être obtenue ({ $error }) : l’original du modèle est téléchargé depuis { $server }

# draft
semantic_fetch = Télécharger le modèle des recherches sémantiques

# draft
semantic_fetch_button = Télécharger

# draft
semantic_fetch_description = Télécharger le modèle dont les recherches sémantiques (about:) ont besoin dans le dossier de données de Skwir, depuis le serveur que nomme `semantic.source` : la copie de Skwir sur { $offered } (`skwir`, par défaut ; l’original sur { $original } là où elle ne peut être obtenue), ou l’original seul, allégé ici (`original`). Chaque fichier est vérifié d’après la taille et l’empreinte inscrites pour lui ; rien d’autre n’est envoyé ni téléchargé. Affiché dans Activité, avec Annuler, jusqu’à ce que le modèle soit en place ; les recherches sémantiques répondent dès la prochaine lecture des dossiers indexés (`index.build` les lit tout de suite).

# draft
semantic_fetch_now = Télécharger

# draft
semantic_fetch_removing = Le modèle des recherches sémantiques est en cours de suppression : téléchargez-le une fois sa suppression terminée

# draft
semantic_fetch_stopped = Le téléchargement du modèle des recherches sémantiques a été arrêté

# draft
semantic_fetched = Le modèle est en place : les recherches sémantiques répondent une fois les dossiers indexés lus

# draft
semantic_fetching = Téléchargement du modèle des recherches sémantiques depuis { $server }

# draft
semantic_fetching_already = Le modèle des recherches sémantiques est déjà en cours de téléchargement

# draft
semantic_fetching_original = Téléchargement de l’original du modèle des recherches sémantiques depuis { $server }

# draft
semantic_making = Allègement du modèle des recherches sémantiques

# draft
semantic_model_absent = Pas sur cet ordinateur : { $size } depuis { $server }, ou, là où la copie de Skwir ne peut être obtenue, son original, { $original_size } depuis { $original }

# draft
semantic_model_absent_alone = Pas sur cet ordinateur : { $size } depuis { $server }

# draft
semantic_model_absent_original = Pas sur cet ordinateur : { $size } depuis { $server }, allégé ici

# draft
semantic_model_fetching = En cours de téléchargement : Activité montre où il en est

# draft
semantic_model_in_place = Sur cet ordinateur

# draft
semantic_model_removing = En cours de suppression

# draft
semantic_model_replaced = { $path } ne contient plus le modèle que Skwir avait trouvé

# draft
semantic_model_rows_unread = ses lignes n’ont pas pu être lues

# draft
semantic_model_unread = Le modèle n’a pas pu être lu : { $error }

# draft
semantic_models = Modèle

# draft
semantic_models_description_first = Les recherches sémantiques ont besoin de ce modèle sur cet ordinateur.

# draft
semantic_models_description_more = Il est téléchargé une seule fois, quand vous le demandez, depuis le serveur choisi ci-dessous : rien d’autre n’est envoyé ni téléchargé.

# draft
semantic_models_list = Modèle des recherches sémantiques

# draft
semantic_models_list_description = Le modèle dont les recherches sémantiques (about:) ont besoin, tel que le liste la page Index : son identifiant, son nom, son état (sur cet ordinateur, en cours de téléchargement, absent, ou pourquoi il n’a pas pu être lu) et si Télécharger est proposé, de mémoire

# draft
semantic_models_name = Modèle

# draft
semantic_models_state = État

# draft
semantic_no_data_folder = Aucun dossier de données où mettre le modèle

# draft
semantic_no_model = Aucun modèle pour trouver des fichiers par leur sens : téléchargez-le

# draft
semantic_packs = Modèle de l’index sémantique

# draft
semantic_packs_description_first = Les recherches sémantiques en ont besoin sur cet ordinateur, où il lit le sens des noms et des textes des fichiers.

# draft
semantic_packs_description_more = Il est téléchargé une seule fois, quand vous le demandez, dans votre dossier de données : rien d’autre n’est envoyé ni téléchargé.

# draft
semantic_packs_list = Modèle des recherches sémantiques sur cet ordinateur

# draft
semantic_packs_list_description = Le modèle dont les recherches sémantiques (about:) ont besoin, tel que le liste Paramètres › IA, de mémoire : son identifiant et son nom ; s’il est sur cet ordinateur, ce qu’il fait, sa taille en octets et à qui appartient le dossier où il se trouve (`place` : own, system ou package) ; sinon, son état, et si Télécharger est proposé

# draft
semantic_packs_name = Modèle

# draft
semantic_packs_state = Où il se trouve

# draft
semantic_plugin_description = Les recherches sémantiques (about:) trouvent des fichiers d’après ce que disent leurs noms, dans de nombreuses langues : un index du sens de leurs noms, fait par un modèle téléchargé une fois

# draft
semantic_plugin_title = Index sémantique

# draft
semantic_question = Les recherches sémantiques ont besoin d’un modèle, { $size } depuis { $server }, ou, là où la copie de Skwir ne peut être obtenue, son original, { $original_size } depuis { $original } : le télécharger maintenant ?

# draft
semantic_question_alone = Les recherches sémantiques ont besoin d’un modèle, { $size } depuis { $server } : le télécharger maintenant ?

# draft
semantic_question_original = Les recherches sémantiques ont besoin d’un modèle, { $size } depuis { $server }, allégé ici : le télécharger maintenant ?

# draft
semantic_read_now = Les lire maintenant

# draft
semantic_remove = Supprimer le modèle des recherches sémantiques

# draft
semantic_remove_asks = Supprimer { $model } libère { $size } dans votre dossier de données : les recherches sémantiques ne trouvent rien tant qu’il n’est pas de nouveau téléchargé.

# draft
semantic_remove_description = Supprimer du dossier de données de Skwir le modèle dont les recherches sémantiques (about:) ont besoin, par son identifiant tel que le liste `semantic.packs` : il est d’abord libéré, et les recherches sémantiques ne trouvent rien jusqu’à ce qu’il soit de nouveau téléchargé (`semantic.fetch`). Les vecteurs calculés avec lui restent dans le cache, gardés pour lui : réutilisés, et comptés dans la place de l’index sémantique (`semantic.mb`), une fois qu’il est de nouveau téléchargé ; la première exécution d’un autre modèle les supprime. Jamais un modèle que le système ou un paquet a installé, ni un modèle en cours de téléchargement

# draft
semantic_remove_fetching = Le modèle des recherches sémantiques est en cours de téléchargement : supprimez-le une fois son téléchargement terminé

# draft
semantic_remove_unknown = { $id } n’est pas le modèle que les recherches sémantiques ont trouvé

# draft
semantic_room_full = Plus de place : les fichiers pas encore indexés sont laissés de côté, et les recherches sémantiques parcourent leurs dossiers ; augmentez la place pour les indexer.

# draft
semantic_room_mb = Place pour l’index sémantique

# draft
semantic_room_mb_description_first = En mégaoctets, dans le cache.

# draft
semantic_room_mb_description_more = Au-delà, plus rien n’est lu pour l’index tant que de la place n’a pas été libérée.

# draft
semantic_section = Index sémantique

# draft
semantic_similar_meaning = Par le sens

# draft
semantic_source = Provenance du modèle

# draft
semantic_source_description_first = Dans les deux cas, le modèle est le même, vérifié fichier par fichier.

# draft
semantic_source_description_more = Là où la copie de Skwir ne peut être obtenue, l’original est téléchargé et allégé ici.

# draft
semantic_source_original = L’original, { $size } depuis { $server }, allégé ici

# draft
semantic_source_skwir = La copie de Skwir, { $size } depuis { $server }
